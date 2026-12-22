use crate::hooks::guardrails::commands::base;
use crate::hooks::guardrails::plain;
use crate::project::allowed;
use json::Value;
use sdk::Attempt;
use sdk::ports::Files;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

const COMMANDS: &str = "Bash";
const NEVER: [&str; 4] = [
    "ConnectorPost",
    "ConnectorCall",
    "Monitor",
    "RunSlashCommand",
];
const WRAPPERS: [&str; 17] = [
    "sh", "bash", "zsh", "dash", "ksh", "env", "sudo", "xargs", "eval", "exec", "command",
    "builtin", "time", "nohup", "nice", "source", ".",
];
const FAMILIES: [(&str, usize); 4] = [("git", 1), ("cargo", 1), ("gh", 2), ("kubectl", 1)];

#[derive(Clone, PartialEq, Eq)]
struct Allowance {
    scope: String,
    expanded: Vec<(usize, usize)>,
}

#[derive(Default)]
struct Kept {
    allowed: Vec<Allowance>,
    asked: Option<(String, Option<Allowance>)>,
    mode: Option<usize>,
}

#[derive(Clone, Default)]
pub struct Always {
    kept: Arc<Mutex<Kept>>,
    relayed: Arc<OnceLock<String>>,
}

pub fn relayed_path(home: &str, task: &str) -> String {
    format!("{home}/agents/always/{task}.json")
}

fn listed(read: &str) -> Vec<String> {
    let parsed = json::parse(read).unwrap_or(Value::Null);
    let tools = parsed.as_array().unwrap_or_default();
    tools
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

pub fn remember_relayed(files: &dyn Files, path: &str, tool: &str) -> Result<(), String> {
    let mut tools = files
        .read(path)
        .map(|read| listed(&read))
        .unwrap_or_default();
    if !tools.iter().any(|known| known == tool) {
        tools.push(tool.to_string());
    }
    let tools = tools.into_iter().map(Value::String).collect();
    files.write(path, &Value::Array(tools).to_json())
}

fn written(word: &str) -> bool {
    let plain = |c: char| !c.is_whitespace() && !"(),".contains(c);
    !word.is_empty() && word.chars().all(plain)
}

fn simple(word: &str) -> bool {
    written(word) && !word.starts_with('-')
}

fn command(words: &[String]) -> Option<String> {
    let program = words.first().filter(|word| simple(word))?;
    if WRAPPERS.contains(&base(program)) {
        return None;
    }
    let family = FAMILIES.iter().find(|(name, _)| name == program);
    let verbs = family.map_or(0, |(_, verbs)| *verbs);
    let named = words.len() > verbs && words[1..=verbs].iter().all(|word| simple(word));
    if verbs > 0 && named {
        return Some(format!("{COMMANDS}({}:*)", words[..=verbs].join(" ")));
    }
    let widened = words
        .last()
        .is_some_and(|word| word == "*" || word.ends_with(":*"));
    let whole = !widened && words.iter().all(|word| written(word));
    whole.then(|| format!("{COMMANDS}({})", words.join(" ")))
}

pub fn scope(tool: &str, args: &Value) -> Option<String> {
    if NEVER.contains(&tool) {
        return None;
    }
    if tool != COMMANDS {
        return Some(tool.to_string());
    }
    let words = plain::words(args.get("command")?.as_str()?)?;
    command(&words)
}

fn expanded(scope: &str, args: &Value) -> Vec<(usize, usize)> {
    let command = args.get("command").and_then(Value::as_str);
    let words = scope.split(' ').count();
    command.map_or(Vec::new(), |command| plain::expanded(command, words))
}

impl Allowance {
    fn of(attempt: &Attempt) -> Option<Allowance> {
        let scope = scope(attempt.tool, attempt.args)?;
        let expanded = expanded(&scope, attempt.args);
        Some(Allowance { scope, expanded })
    }

    fn covers(&self, attempt: &Attempt) -> bool {
        if !self.scope.starts_with(&format!("{COMMANDS}(")) {
            return self.scope == attempt.tool;
        }
        let fits = allowed::parse(&self.scope).is_ok_and(|rules| allowed::allows(&rules, attempt));
        fits && self.expanded == expanded(&self.scope, attempt.args)
    }
}

impl Always {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn remember(&self, tool: &str) {
        let mut kept = self.kept();
        let Some((_, given)) = kept.asked.take_if(|(asked, _)| asked == tool) else {
            return;
        };
        if let Some(given) = given.filter(|given| !kept.allowed.contains(given)) {
            kept.allowed.push(given);
        }
    }

    pub fn relay(&self, path: String) {
        let _ = self.relayed.set(path);
    }

    pub fn asked(&self, attempt: &Attempt) {
        let given = Allowance::of(attempt);
        self.kept().asked = Some((attempt.tool.to_string(), given));
    }

    pub fn clear(&self) {
        let mut kept = self.kept();
        kept.allowed.clear();
        kept.asked = None;
    }

    pub fn within(&self, mode: usize) {
        let changed = self
            .kept()
            .mode
            .replace(mode)
            .is_some_and(|last| last != mode);
        if changed {
            self.clear();
        }
    }

    fn relayed(&self, files: &dyn Files) {
        let Some(path) = self.relayed.get() else {
            return;
        };
        let tools = listed(&files.read(path).unwrap_or_default());
        if tools.is_empty() {
            return;
        }
        let _ = files.write(path, "[]");
        for tool in tools {
            self.remember(&tool);
        }
    }

    pub fn holds(&self, attempt: &Attempt) -> bool {
        self.relayed(attempt.files);
        let kept = self.kept();
        kept.allowed.iter().any(|given| given.covers(attempt))
    }
}

#[cfg(test)]
mod tests;
