use super::git::{Git, quoted};
use harness::metrics::Commit;
use json::Value;
use sys::calendar::instant_seconds;

const MOST: usize = 30;
const FIELDS: &str = "state,createdAt,mergedAt,closedAt,reviews,commits";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pulls {
    pub opened: usize,
    pub checked: usize,
    pub merged: usize,
    pub closed: usize,
    pub reviews: Vec<u64>,
    pub commits: u64,
    pub human: u64,
    pub problem: Option<String>,
}

fn unique(urls: &[String]) -> Vec<&str> {
    let mut kept: Vec<&str> = Vec::new();
    for url in urls {
        if !kept.contains(&url.as_str()) {
            kept.push(url);
        }
    }
    kept
}

pub fn examine(git: &Git, urls: &[String], made: &[Commit]) -> Pulls {
    let urls = unique(urls);
    let agent: Vec<&str> = made.iter().map(|commit| commit.sha.as_str()).collect();
    let mut pulls = Pulls {
        opened: urls.len(),
        ..Pulls::default()
    };
    for url in urls.iter().skip(urls.len().saturating_sub(MOST)) {
        let command = format!("gh pr view {} --json {FIELDS}", quoted(url));
        let viewed = git
            .run(git.root, &command)
            .and_then(|text| json::parse(&text));
        match viewed {
            Ok(pull) => pulls.add(&pull, &agent),
            Err(problem) => pulls.problem = Some(problem),
        }
    }
    pulls
}

fn seconds(value: &Value, key: &str) -> Option<i64> {
    value
        .get(key)
        .and_then(Value::as_str)
        .and_then(instant_seconds)
}

fn listed<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).unwrap_or(&[])
}

fn coauthored(commit: &Value) -> bool {
    let email = sys::brand::email();
    let authors = listed(commit, "authors").iter();
    let mut emails = authors.filter_map(|author| author.get("email").and_then(Value::as_str));
    emails.any(|given| given == email)
}

impl Pulls {
    fn add(&mut self, pull: &Value, agent: &[&str]) {
        self.checked += 1;
        match pull.get("state").and_then(Value::as_str) {
            Some("MERGED") => self.merged += 1,
            Some("CLOSED") => self.closed += 1,
            _ => {}
        }
        let reviewed = listed(pull, "reviews")
            .iter()
            .filter_map(|review| seconds(review, "submittedAt"))
            .min();
        let ended = || seconds(pull, "mergedAt").or_else(|| seconds(pull, "closedAt"));
        let created = seconds(pull, "createdAt");
        if let (Some(created), Some(then)) = (created, reviewed.or_else(ended)) {
            self.reviews
                .push(u64::try_from(then - created).unwrap_or(0));
        }
        for commit in listed(pull, "commits") {
            let oid = commit.get("oid").and_then(Value::as_str).unwrap_or("");
            let known = agent.iter().any(|sha| oid.starts_with(sha)) || coauthored(commit);
            let after = seconds(commit, "committedDate")
                .zip(created)
                .is_some_and(|(made, opened)| made > opened);
            self.commits += 1;
            self.human += u64::from(!known && after);
        }
    }
}

#[cfg(test)]
mod tests {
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
}
