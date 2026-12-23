use super::{Offered, lines};
use builtin::metrics::{Metrics, Seen};

fn named(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn what_was_used_is_counted_and_what_is_offered_and_was_not_is_said() {
    let metrics = Metrics {
        seen: Seen {
            tools: vec![("Grep".to_string(), 12)],
            ..Seen::default()
        },
        agents: vec![("explore".to_string(), 2)],
        ..Metrics::default()
    };
    let offered = Offered {
        tools: named(&["Grep", "RepoMap"]),
        agents: named(&["explore", "plan"]),
        skills: named(&["commit"]),
    };
    let shown = lines(&metrics, &offered).join("\n");
    for expected in [
        "Grep      12",
        "RepoMap   not used",
        "explore   2",
        "plan      not used",
        "commit   not used",
        "background are not counted",
    ] {
        assert!(shown.contains(expected), "{expected}: {shown}");
    }
    assert_eq!(shown.matches("Grep").count(), 1);
}

#[test]
fn a_section_with_nothing_to_name_shows_a_dash() {
    let shown = lines(&Metrics::default(), &Offered::default());
    assert_eq!(shown.iter().filter(|line| *line == "  —").count(), 3);
}
