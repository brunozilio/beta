use super::code::{Measured, Quality, density};
use super::commits::Commits;
use super::pulls::Pulls;
use super::shown::{Row, none, rate, row, rows, spread};
use words::tr;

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
mod tests;
