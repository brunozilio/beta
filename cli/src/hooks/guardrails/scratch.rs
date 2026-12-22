use super::workspace::{resolve, scratch, within};
use json::Value;
use sdk::{Attempt, Past};

const COMMAND: &str = "RunSlashCommand";
const ALLOWED: [&str; 9] = [
    "clear", "compact", "context", "metrics", "recap", "rename", "skills", "status", "usage",
];

pub(crate) const INSIDE: [&str; 2] = ["Bash", "Monitor"];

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
        let inside = INSIDE.contains(&attempt.tool);
        let temporary = |path: &str| scratch(&resolve(attempt.root, path));
        let outside = |path: &&String| {
            let held = within(attempt.root, &resolve(attempt.root, path));
            !held && !(inside && temporary(path))
        };
        match attempt.paths.iter().find(outside) {
            None => Ok(()),
            Some(path) if temporary(path) => Err(format!(
                "{path} is in the computer's /tmp, which this session does not reach: its commands run in a sandbox with a /tmp of its own; read or write it there with Bash, or keep the file in the workspace {}",
                attempt.root
            )),
            Some(path) => Err(format!(
                "{path} is outside the sandbox this session runs in, which holds only the workspace {} and a /tmp of its own",
                attempt.root
            )),
        }
    }
}

#[cfg(test)]
mod tests;
