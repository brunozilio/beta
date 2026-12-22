use crate::value::text;
use json::Value;

const TOOL: &str = "Bash";
const ARGUMENTS: [&str; 4] = ["command", "description", "timeout", "run_in_background"];
const LONGEST: usize = 200;
const WRITTEN: usize = 2_000;
const SHELL: &str = ";|&<>$`(){}[]\\*?!~#";
const FAMILIES: [(&str, &[&str]); 2] = [
    ("git", &["add", "commit"]),
    ("cargo", &["build", "check", "clippy", "fmt", "test"]),
];
const REROUTES: [&str; 2] = ["--config", "-Z"];
const WEIGHTY: [&str; 33] = [
    "rm",
    "rmdir",
    "unlink",
    "shred",
    "dd",
    "mkfs",
    "truncate",
    "wipe",
    "kill",
    "pkill",
    "killall",
    "delete",
    "destroy",
    "drop",
    "prune",
    "purge",
    "reset",
    "clean",
    "remove",
    "uninstall",
    "force",
    "hard",
    "push",
    "publish",
    "deploy",
    "release",
    "rollback",
    "revoke",
    "shutdown",
    "reboot",
    "chmod",
    "chown",
    "sudo",
];

fn alone(input: &Value) -> bool {
    let known = |(name, _): &(String, Value)| ARGUMENTS.contains(&name.as_str());
    let whole = input.as_object().is_some_and(|all| all.iter().all(known));
    let stays = input.get("run_in_background");
    whole && stays.is_none_or(|stays| *stays == Value::Bool(false))
}

fn weighty(word: &str) -> bool {
    let word = word.to_lowercase();
    let mut pieces = word.split(|each: char| !each.is_alphanumeric());
    pieces.any(|piece| WEIGHTY.contains(&piece))
}

fn reroutes(word: &str) -> bool {
    let bare = word.replace(['"', '\''], "");
    REROUTES.iter().any(|each| bare.starts_with(each))
}

fn words(command: &str) -> Option<Vec<&str>> {
    let plain = |each: char| !each.is_control() && !SHELL.contains(each);
    let fits = command.len() <= WRITTEN && command.chars().all(plain);
    fits.then(|| command.split(' ').filter(|word| !word.is_empty()).collect())
}

fn everyday(action: &str) -> bool {
    let named = action.split_once(' ');
    named.is_some_and(|(program, verb)| {
        let mut known = FAMILIES.iter();
        known.any(|(each, verbs)| *each == program && verbs.contains(&verb))
    })
}

pub fn action(scope: &str) -> Option<(&str, bool)> {
    let inner = scope.strip_prefix(TOOL)?.strip_prefix('(')?;
    let inner = inner.strip_suffix(')')?;
    let (action, family) = match inner.strip_suffix(":*") {
        Some(action) => (action, true),
        None => (inner, false),
    };
    let fits = scope.len() <= LONGEST && !action.trim().is_empty();
    let lasting = match family {
        true => everyday(action),
        false => words(action).is_some_and(|all| !all.iter().any(|word| weighty(word))),
    };
    (fits && lasting).then_some((action, family))
}

pub fn shown(scope: &str) -> Option<String> {
    action(scope).map(|(action, family)| match family {
        true => format!("{action} *"),
        false => action.to_string(),
    })
}

pub fn scope(ask: &Value) -> Option<&str> {
    let reasoned = ask
        .get("reason")
        .is_some_and(|reason| *reason != Value::Null);
    if text(ask, "ask") != "permission" || text(ask, "tool") != TOOL || reasoned {
        return None;
    }
    let scope = text(ask, "always");
    let (action, family) = action(scope)?;
    let input = ask.get("input").filter(|input| alone(input))?;
    let given = words(input.get("command")?.as_str()?)?;
    let wanted: Vec<&str> = action.split(' ').collect();
    let same = given.starts_with(&wanted) && (family || given.len() == wanted.len());
    let steady = !family || !given.iter().any(|word| reroutes(word));
    (same && steady).then_some(scope)
}

#[cfg(test)]
mod tests;
