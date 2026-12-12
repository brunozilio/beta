use super::code::{Measured, Quality, density};
use super::commits::Commits;
use super::pulls::Pulls;
use super::shown::{Row, none, rate, row, rows, spread};
use sys::tr;

pub fn delivery(pulls: &Pulls, commits: &Commits) -> Vec<String> {
    let reviews: Vec<u64> = pulls.reviews.iter().map(|seconds| seconds * 1000).collect();
    let decided = (pulls.merged + pulls.closed) as u64;
    let table: Vec<Row> = vec![
        row(tr!("Pull requests opened"), pulls.opened.to_string()),
        row(tr!("Acceptance rate"), rate(pulls.merged as u64, decided)),
        row(tr!("Review time"), spread(&reviews)),
        row(tr!("Human edit rate"), rate(pulls.human, pulls.commits)),
        row(tr!("Agent commits"), checked(commits)),
        row(
            tr!("Regression rate"),
            rate(commits.reverted as u64, commits.found as u64),
        ),
        row(
            tr!("Rework rate"),
            rate(commits.reworked as u64, commits.found as u64),
        ),
    ];
    let mut lines = rows(&table);
    lines.push(String::new());
    lines.push(tr!("Regression: an agent commit that was reverted.").to_string());
    lines.push(tr!("Rework: a fix by someone else on its files within 14 days.").to_string());
    lines.push(tr!("Human edits: commits pushed to its pull request after it opened.").to_string());
    if let Some(problem) = &pulls.problem {
        lines.push(tr!(
            "Some pull requests could not be read with gh: {}",
            problem
        ));
    }
    lines
}

fn checked(commits: &Commits) -> String {
    if commits.made == commits.found {
        return commits.made.to_string();
    }
    tr!("{} ({} still found in git)", commits.made, commits.found)
}

pub fn code(quality: &Quality, commits: &Commits) -> Vec<String> {
    let net = commits.added as i64 - commits.removed as i64;
    let table: Vec<Row> = vec![
        row(tr!("Lines of code"), quality.lines.to_string()),
        row(
            tr!("Code smell density"),
            measured(&quality.smells, quality.lines),
        ),
        row(
            tr!("SAST vulnerability density"),
            measured(&quality.vulnerabilities, quality.lines),
        ),
        row(tr!("Churn: lines added"), format!("+{}", commits.added)),
        row(tr!("Churn: lines removed"), format!("-{}", commits.removed)),
        row(tr!("Churn: net lines"), format!("{net:+}")),
    ];
    let mut lines = rows(&table);
    lines.push(String::new());
    lines.push(tr!("Densities are per thousand lines of code.").to_string());
    lines.push(tr!("Churn counts the lines of the agent's commits.").to_string());
    let unset = [&quality.smells, &quality.vulnerabilities]
        .into_iter()
        .any(|measured| *measured == Measured::Unset);
    if unset {
        lines.push(tr!("Set metrics.smells and metrics.vulnerabilities in").to_string());
        lines.push(tr!("config.json to read them from a connector.").to_string());
    }
    lines
}

fn measured(measured: &Measured, lines: u64) -> String {
    match measured {
        Measured::Unset => tr!("not set").to_string(),
        Measured::Failed(problem) => problem.clone(),
        Measured::Found(count) => match density(*count, lines) {
            Some(density) => tr!("{} per KLOC ({} found)", format!("{density:.2}"), count),
            None => none(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{code, delivery};
    use crate::views::metrics::code::{Measured, Quality};
    use crate::views::metrics::commits::Commits;
    use crate::views::metrics::pulls::Pulls;

    fn commits() -> Commits {
        Commits {
            made: 5,
            found: 4,
            reverted: 1,
            reworked: 2,
            added: 120,
            removed: 20,
        }
    }

    #[test]
    fn the_delivery_tab_shows_pull_requests_and_what_became_of_the_agent_s_commits() {
        let pulls = Pulls {
            opened: 3,
            checked: 3,
            merged: 2,
            closed: 1,
            reviews: vec![3_600, 7_200],
            commits: 6,
            human: 3,
            problem: None,
        };
        let shown = delivery(&pulls, &commits()).join("\n");
        assert!(shown.contains("66.7%  (2/3)"), "{shown}");
        assert!(shown.contains("median 1h 30m"), "{shown}");
        assert!(shown.contains("5 (4 still found in git)"), "{shown}");
        assert!(shown.contains("25.0%  (1/4)"), "{shown}");
        assert!(shown.contains("50.0%  (2/4)"), "{shown}");
    }

    #[test]
    fn the_code_tab_shows_densities_per_thousand_lines_and_the_churn() {
        let quality = Quality {
            lines: 20_000,
            smells: Measured::Found(50.0),
            vulnerabilities: Measured::Unset,
        };
        let shown = code(&quality, &commits()).join("\n");
        assert!(shown.contains("2.50 per KLOC (50 found)"), "{shown}");
        assert!(shown.contains("not set"), "{shown}");
        assert!(
            shown.contains("Churn: net lines             +100"),
            "{shown}"
        );
        assert!(shown.contains("metrics.vulnerabilities"), "{shown}");
    }
}
