use super::{Helped, helped_from, helped_json};
use crate::metrics::{Commit, Seen};

#[test]
fn what_a_helper_did_comes_back_as_it_was_written() {
    let seen = Seen {
        steps: 3,
        calls: 4,
        errors: 1,
        tools: vec![("Bash".to_string(), 3), ("Grep".to_string(), 1)],
        blocked: vec![("secrets".to_string(), 1)],
        memory_reads: 2,
        commits: vec![Commit {
            folder: "/w".to_string(),
            sha: "abc1234".to_string(),
        }],
        pulls: vec!["https://github.com/o/r/pull/1".to_string()],
        ..Seen::default()
    };
    let helped = Helped {
        at: 1_000,
        agent: "explore".to_string(),
        seen,
    };
    let line = json::parse(&helped_json(&helped).to_json()).unwrap();
    assert_eq!(helped_from(&line), Some(helped));
    assert_eq!(
        helped_from(&json::parse(r#"{"record":"turn"}"#).unwrap()),
        None
    );
}
