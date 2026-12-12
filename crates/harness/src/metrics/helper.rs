use super::RECORD;
use super::transcript::{Commit, Seen};
use crate::codec::{object, string, text};
use json::Value;

const HELPER: &str = "helper";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Helped {
    pub at: i64,
    pub agent: String,
    pub seen: Seen,
}

fn counts(pairs: &[(String, u64)]) -> Value {
    let pair = |(name, count): &(String, u64)| {
        Value::Array(vec![string(name), Value::Number(*count as f64)])
    };
    Value::Array(pairs.iter().map(pair).collect())
}

fn counts_from(value: Option<&Value>) -> Vec<(String, u64)> {
    let pairs = value.and_then(Value::as_array).unwrap_or_default();
    let pair = |pair: &Value| {
        let pair = pair.as_array()?;
        let name = pair.first()?.as_str()?.to_string();
        Some((name, pair.get(1)?.as_f64()?.max(0.0) as u64))
    };
    pairs.iter().filter_map(pair).collect()
}

fn numbers(seen: &Seen) -> [(&'static str, u64); 10] {
    [
        ("steps", seen.steps),
        ("calls", seen.calls),
        ("errors", seen.errors),
        ("declined", seen.declined),
        ("cancelled", seen.cancelled),
        ("unattended", seen.unattended),
        ("asked", seen.asked),
        ("memory_reads", seen.memory_reads),
        ("memory_writes", seen.memory_writes),
        ("visible", seen.visible),
    ]
}

pub fn helped_json(helped: &Helped) -> Value {
    let seen = &helped.seen;
    let mut fields = vec![
        (RECORD, string(HELPER)),
        ("at", Value::Number(helped.at as f64)),
        ("agent", string(&helped.agent)),
    ];
    for (key, count) in numbers(seen) {
        fields.push((key, Value::Number(count as f64)));
    }
    fields.push(("tools", counts(&seen.tools)));
    fields.push(("blocked", counts(&seen.blocked)));
    let commit = |commit: &Commit| {
        object(vec![
            ("folder", string(&commit.folder)),
            ("sha", string(&commit.sha)),
        ])
    };
    let commits = seen.commits.iter().map(commit).collect();
    fields.push(("commits", Value::Array(commits)));
    let pulls = seen.pulls.iter().map(|url| string(url)).collect();
    fields.push(("pulls", Value::Array(pulls)));
    object(fields)
}

pub fn helped_from(value: &Value) -> Option<Helped> {
    if text(value, RECORD) != HELPER {
        return None;
    }
    let whole = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let listed = |key: &str| value.get(key).and_then(Value::as_array).unwrap_or_default();
    let mut seen = Seen::default();
    let keys: Vec<&str> = numbers(&seen).iter().map(|(key, _)| *key).collect();
    let fields = [
        &mut seen.steps,
        &mut seen.calls,
        &mut seen.errors,
        &mut seen.declined,
        &mut seen.cancelled,
        &mut seen.unattended,
        &mut seen.asked,
        &mut seen.memory_reads,
        &mut seen.memory_writes,
        &mut seen.visible,
    ];
    for (field, key) in fields.into_iter().zip(keys) {
        *field = whole(key).max(0.0) as u64;
    }
    seen.tools = counts_from(value.get("tools"));
    seen.blocked = counts_from(value.get("blocked"));
    let commit = |commit: &Value| Commit {
        folder: text(commit, "folder").to_string(),
        sha: text(commit, "sha").to_string(),
    };
    seen.commits = listed("commits").iter().map(commit).collect();
    let pulls = listed("pulls").iter().filter_map(Value::as_str);
    seen.pulls = pulls.map(str::to_string).collect();
    Some(Helped {
        at: whole("at") as i64,
        agent: text(value, "agent").to_string(),
        seen,
    })
}

#[cfg(test)]
mod tests {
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
}
