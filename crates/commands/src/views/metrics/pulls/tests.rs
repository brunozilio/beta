use super::{Git, examine};
use harness::metrics::Commit;
use testkit::Memory;

const MERGED: &str = r#"{"state":"MERGED","createdAt":"2026-12-01T10:00:00Z","mergedAt":"2026-12-01T14:00:00Z","closedAt":"2026-12-01T14:00:00Z","reviews":[{"submittedAt":"2026-12-01T12:00:00Z"}],"commits":[{"oid":"abc1234ff","committedDate":"2026-12-01T13:00:00Z"},{"oid":"0000001","committedDate":"2026-12-01T13:30:00Z"},{"oid":"0000002","committedDate":"2026-12-01T09:00:00Z"}]}"#;
const CLOSED: &str = r#"{"state":"CLOSED","createdAt":"2026-12-02T10:00:00Z","mergedAt":null,"closedAt":"2026-12-02T11:00:00Z","reviews":[],"commits":[{"oid":"def5678","committedDate":"2026-12-02T10:30:00Z"}]}"#;

#[test]
fn acceptance_review_time_and_human_commits_come_from_each_pull_request() {
    let disk = Memory::default();
    disk.output(0, MERGED);
    disk.output(0, CLOSED);
    let git = Git {
        shell: &disk,
        files: &disk,
        root: "/w",
    };
    let urls = [
        "https://github.com/o/r/pull/1".to_string(),
        "https://github.com/o/r/pull/1".to_string(),
        "https://github.com/o/r/pull/2".to_string(),
    ];
    let made = [Commit {
        folder: String::new(),
        sha: "abc1234".to_string(),
    }];
    let pulls = examine(&git, &urls, &made);
    assert_eq!((pulls.opened, pulls.checked), (2, 2));
    assert_eq!((pulls.merged, pulls.closed), (1, 1));
    assert_eq!(pulls.reviews, vec![7_200, 3_600]);
    assert_eq!((pulls.commits, pulls.human), (4, 2));
    assert_eq!(
        disk.commands()[0],
        "gh pr view 'https://github.com/o/r/pull/1' --json state,createdAt,mergedAt,closedAt,reviews,commits"
    );
}

#[test]
fn a_missing_gh_is_reported_once_instead_of_counted() {
    let disk = Memory::default();
    disk.output(127, "sh: gh: command not found");
    let git = Git {
        shell: &disk,
        files: &disk,
        root: "/w",
    };
    let pulls = examine(&git, &["https://github.com/o/r/pull/3".to_string()], &[]);
    assert_eq!((pulls.opened, pulls.checked), (1, 0));
    assert_eq!(pulls.problem.as_deref(), Some("sh: gh: command not found"));
}

#[test]
fn a_commit_that_names_the_agent_as_coauthor_is_not_a_human_edit() {
    let disk = Memory::default();
    let email = sys::brand::email();
    disk.output(0, &format!(
            r#"{{"state":"OPEN","createdAt":"2026-12-02T10:00:00Z","reviews":[],"commits":[{{"oid":"1111111","committedDate":"2026-12-02T10:30:00Z","authors":[{{"email":"me@x.io"}},{{"email":"{email}"}}]}}]}}"#
        ));
    let git = Git {
        shell: &disk,
        files: &disk,
        root: "/w",
    };
    let pulls = examine(&git, &["https://github.com/o/r/pull/4".to_string()], &[]);
    assert_eq!((pulls.commits, pulls.human), (1, 0));
}
