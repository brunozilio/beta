use crate::hooks::guardrails::secrets::lexer::{Token, tokens};
use crate::tools::glob::Glob;
use sdk::Attempt;

#[derive(Debug, Clone)]
enum Rule {
    Any,
    Command { words: Vec<String>, prefix: bool },
    Paths(Glob),
}

#[derive(Debug, Clone)]
pub struct Allowed {
    tool: String,
    rule: Rule,
}

pub fn parse(text: &str) -> Result<Vec<Allowed>, String> {
    let mut allowed = Vec::new();
    for entry in entries(text) {
        let (name, inner) = match entry.split_once('(') {
            Some((name, rest)) => match rest.strip_suffix(')') {
                Some(inner) => (name, Some(inner.trim())),
                None => return Err(format!("`{entry}` in `allowed-tools` misses its `)`")),
            },
            None => (entry.as_str(), None),
        };
        let tools = tools(name);
        for tool in &tools {
            allowed.push(Allowed {
                tool: tool.to_string(),
                rule: rule(tool, inner)?,
            });
        }
    }
    Ok(allowed)
}

pub fn allows(allowed: &[Allowed], attempt: &Attempt) -> bool {
    allowed
        .iter()
        .any(|each| each.tool == attempt.tool && fits(&each.rule, attempt))
}

fn entries(text: &str) -> Vec<String> {
    let mut entries = Vec::new();
    let mut entry = String::new();
    let mut depth = 0usize;
    for letter in text.chars() {
        match letter {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 && (letter.is_whitespace() || letter == ',') {
            if !entry.is_empty() {
                entries.push(std::mem::take(&mut entry));
            }
            continue;
        }
        entry.push(letter);
    }
    if !entry.is_empty() {
        entries.push(entry);
    }
    entries
}

fn tools(name: &str) -> Vec<&str> {
    vec![crate::tools::renamed::renamed(name)]
}

fn rule(tool: &str, inner: Option<&str>) -> Result<Rule, String> {
    let Some(inner) = inner.filter(|inner| !inner.is_empty() && *inner != "*") else {
        return Ok(Rule::Any);
    };
    if tool.starts_with("Bash") {
        let (command, prefix) = match inner
            .strip_suffix(":*")
            .or_else(|| inner.strip_suffix(" *"))
        {
            Some(command) => (command, true),
            None => (inner, false),
        };
        let words = command.split_whitespace().map(str::to_string).collect();
        return Ok(Rule::Command { words, prefix });
    }
    let pattern = inner.strip_prefix("./").unwrap_or(inner);
    Glob::new(pattern).map(Rule::Paths)
}

fn fits(rule: &Rule, attempt: &Attempt) -> bool {
    match rule {
        Rule::Any => true,
        Rule::Command { words, prefix } => commanded(attempt).is_some_and(|said| {
            let starts = said.len() >= words.len() && said[..words.len()] == words[..];
            starts && (*prefix || said.len() == words.len())
        }),
        Rule::Paths(glob) => {
            let root = format!("{}/", attempt.root.trim_end_matches('/'));
            let inside = |path: &String| {
                path.strip_prefix(&root)
                    .is_some_and(|relative| glob.matches(relative))
            };
            !attempt.paths.is_empty() && attempt.paths.iter().all(inside)
        }
    }
}

fn commanded(attempt: &Attempt) -> Option<Vec<String>> {
    let command = attempt.args.get("command")?.as_str()?;
    let mut words = Vec::new();
    for token in tokens(command) {
        match token {
            Token::Word(word) => words.push(word),
            _ => return None,
        }
    }
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod tests;
