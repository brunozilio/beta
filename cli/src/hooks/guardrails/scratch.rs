use super::workspace::{resolve, within};
use json::Value;
use sdk::{Attempt, Past};

const COMMAND: &str = "RunSlashCommand";
const ALLOWED: [&str; 9] = [
    "clear", "compact", "context", "metrics", "recap", "rename", "skills", "status", "usage",
];

pub(super) struct Scratch;

fn changes(attempt: &Attempt) -> Option<String> {
    let asked = attempt.args.get("command").and_then(Value::as_str);
    let asked = asked.filter(|_| attempt.tool == COMMAND)?;
    let name = asked.trim().trim_start_matches('/');
    let name = name.split_whitespace().next().unwrap_or_default();
    (!ALLOWED.contains(&name)).then(|| name.to_string())
}

impl Scratch {
    pub(super) fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if let Some(name) = changes(attempt) {
            return Err(format!(
                "/{name} reaches outside the sandbox this session runs in; the person types it themselves when they want it"
            ));
        }
        let outside = |path: &&String| !within(attempt.root, &resolve(attempt.root, path));
        match attempt.paths.iter().find(outside) {
            None => Ok(()),
            Some(path) => Err(format!(
                "{path} is outside the sandbox this session runs in, which holds only the workspace {}; its /tmp is another one",
                attempt.root
            )),
        }
    }
}

#[cfg(test)]
mod tests;
