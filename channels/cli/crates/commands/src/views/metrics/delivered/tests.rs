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
