mod consolidate;
mod due;
mod text;

use crate::hooks::guardrails::sensitive::{credential, personal};
use json::Value;

pub use due::{Due, due};

pub const AUTO_MEMORY: &str = "auto_memory";
pub const AUTO_CONSOLIDATE: &str = "auto_consolidate";
pub const INDEX: &str = "MEMORY.md";
pub const MAX_LINES: usize = 200;
const MAX_CHARS: usize = 25_000;

pub fn folder(root: &str) -> String {
    format!(
        "{}/{}/memory",
        root.trim_end_matches('/'),
        toolbox::brand::folder()
    )
}

pub fn switched_on(config: &Value, key: &str) -> bool {
    on(config.get(key))
}

pub fn on(value: Option<&Value>) -> bool {
    !matches!(value, Some(Value::Bool(false)))
}

fn fill(text: &str, folder: &str) -> String {
    text.replace("{memory}", folder)
        .replace("{lines}", &MAX_LINES.to_string())
}

pub fn instructions(folder: &str) -> String {
    fill(text::INSTRUCTIONS, folder)
}

pub fn recalled(folder: &str, index: &str) -> Option<String> {
    (!index.trim().is_empty())
        .then(|| format!("{}\n\n{}", fill(text::RECALLED, folder), quoted(index)))
}

pub fn prompt(folder: &str, index: &str) -> String {
    let recalled = recalled(folder, index).unwrap_or_else(|| fill(text::EMPTY, folder));
    format!("{}\n\n{recalled}", instructions(folder))
}

pub fn skill(folder: &str) -> String {
    fill(consolidate::SKILL, folder)
}

pub fn skill_description() -> &'static str {
    consolidate::SKILL_DESCRIPTION
}

pub fn background(folder: &str) -> String {
    format!(
        "{}\n\n{}\n\n{}",
        fill(consolidate::BACKGROUND, folder),
        instructions(folder),
        skill(folder)
    )
}

fn quoted(index: &str) -> String {
    let all: Vec<&str> = index.trim().lines().collect();
    let lines: Vec<&str> = all
        .iter()
        .copied()
        .filter(|line| credential(line).is_none() && personal(line).is_none())
        .collect();
    let held = all.len() - lines.len();
    let mut shown = String::new();
    let mut cut = lines.len() > MAX_LINES;
    for line in lines.iter().take(MAX_LINES) {
        let next = match line.is_empty() {
            true => ">\n".to_string(),
            false => format!("> {line}\n"),
        };
        if shown.len() + next.len() > MAX_CHARS {
            cut = true;
            break;
        }
        shown.push_str(&next);
    }
    let shown = match cut {
        true => format!("{shown}{}", text::CUT),
        false => shown.trim_end().to_string(),
    };
    match held {
        0 => shown,
        _ => format!(
            "{shown}\n\n{}",
            text::HELD.replace("{count}", &held.to_string())
        ),
    }
}

#[cfg(test)]
mod tests;
