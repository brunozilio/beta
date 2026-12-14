use super::git::{Git, quoted};
use builtin::metrics::Commit;
use json::Value;
use toolbox::calendar::instant_seconds;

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
mod tests;
