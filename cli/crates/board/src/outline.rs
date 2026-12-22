use crate::card::item;
use crate::value::{cut, list, object, set, string, text};
use json::Value;

mod page;
mod paths;
mod rest;

pub use page::Page;
use rest::{Rest, Section};

pub const STEPS: usize = 30;
pub const LONG: usize = 400;
const STEPPED: [&str; 6] = ["step", "plan", "change", "implement", "approach", "work"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub line: usize,
    pub text: String,
}

#[derive(Default)]
struct Read {
    title: String,
    titled: Option<usize>,
    lists: Vec<(String, Vec<Step>)>,
    numbered: Vec<Step>,
    bullets: Vec<(String, Step)>,
}

pub fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.bytes().take_while(|each| *each == b'#').count();
    let rest = line.get(level..)?;
    (level > 0 && rest.starts_with(' ')).then(|| (level, rest.trim()))
}

fn ordered(line: &str) -> Option<(u64, &str)> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = line.get(digits..)?;
    let rest = rest
        .strip_prefix(". ")
        .or_else(|| rest.strip_prefix(") "))?;
    Some((line[..digits].parse().ok()?, rest.trim()))
}

fn bullet(line: &str) -> Option<&str> {
    let rest = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))?;
    Some(
        rest.trim_start_matches("[ ] ")
            .trim_start_matches("[x] ")
            .trim(),
    )
}

fn numbered(title: &str) -> Option<&str> {
    if let Some((_, rest)) = ordered(title) {
        return Some(rest);
    }
    let rest = title.strip_prefix("Step")?.strip_prefix(' ')?;
    let rest = rest.trim_start_matches(|each: char| each.is_ascii_digit());
    Some(rest.trim_start_matches([':', '.', ')', ' ']).trim())
}

fn named(section: &str, words: &[&str]) -> bool {
    let lowered = section.to_lowercase();
    words.iter().any(|word| lowered.contains(word))
}

fn titled(text: &str) -> String {
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    let words: Vec<&str> = words
        .iter()
        .map(|word| word.trim_end_matches(':'))
        .collect();
    if matches!(
        words[..],
        ["plan"] | ["the", "plan"] | ["implementation", "plan"]
    ) {
        return String::new();
    }
    let first = text.split_whitespace().next().unwrap_or("");
    let rest = text[first.len()..].trim_start();
    match (words.first(), first.ends_with(':'), rest.split_once(' ')) {
        (Some(&"plan"), true, _) => rest.to_string(),
        (Some(&"plan"), false, Some(("-" | "—", after))) => after.trim().to_string(),
        _ => text.to_string(),
    }
}

impl Read {
    fn line(
        &mut self,
        (section, at, line): (&str, usize, &str),
        list: &mut Option<(String, Vec<Step>)>,
    ) {
        let step = |text: &str| Step {
            line: at,
            text: text.to_string(),
        };
        let flat = line.trim_start();
        let top = line.len() - flat.len() < 2;
        if let Some((number, text)) = ordered(flat).filter(|_| top) {
            if number == 1 || list.is_none() {
                self.lists.extend(list.take());
                *list = Some((section.to_string(), Vec::new()));
            }
            if let Some((_, items)) = list.as_mut() {
                items.push(step(text));
            }
        } else if let Some(text) = bullet(flat).filter(|_| top) {
            self.bullets.push((section.to_string(), step(text)));
        }
    }

    fn of(plan: &str) -> Read {
        let mut read = Read::default();
        let mut section = String::new();
        let mut list: Option<(String, Vec<Step>)> = None;
        let mut fenced = false;
        for (at, line) in plan.lines().enumerate() {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                continue;
            }
            if fenced {
                continue;
            }
            if let Some((level, text)) = heading(line) {
                read.lists.extend(list.take());
                if level == 1 && read.titled.is_none() {
                    read.titled = Some(at);
                    read.title = titled(text);
                } else if let Some(step) = numbered(text).filter(|_| level > 1) {
                    read.numbered.push(Step {
                        line: at,
                        text: step.to_string(),
                    });
                }
                section = text.to_string();
                continue;
            }
            if line.trim().is_empty() {
                continue;
            }
            read.line((&section, at, line), &mut list);
        }
        read.lists.extend(list);
        read
    }

    fn steps(&self) -> Vec<Step> {
        let full = |(_, items): &&(String, Vec<Step>)| !items.is_empty();
        let stepped = self
            .lists
            .iter()
            .filter(full)
            .find(|(section, _)| named(section, &STEPPED));
        let longest = self
            .lists
            .iter()
            .filter(full)
            .max_by_key(|(_, items)| items.len());
        let headed = (self.numbered.len() > 1).then(|| self.numbered.clone());
        let listed = |found: Option<&(String, Vec<Step>)>| found.map(|(_, items)| items.clone());
        let bullets = || {
            let found = self
                .bullets
                .iter()
                .filter(|(section, _)| named(section, &STEPPED));
            found.map(|(_, step)| step.clone()).collect::<Vec<_>>()
        };
        listed(stepped)
            .or(headed)
            .or_else(|| listed(longest))
            .unwrap_or_else(bullets)
    }
}

pub fn stepped(plan: &str) -> Vec<Step> {
    Read::of(plan).steps()
}

pub fn shown(steps: &[Step]) -> Vec<String> {
    let shown = steps.iter().take(STEPS);
    shown.map(|step| cut(&step.text, LONG)).collect()
}

fn drawn(plan: &str, read: &Read, steps: &[Step]) -> Value {
    let said = shown(steps);
    if said.is_empty() {
        return Value::Null;
    }
    let rest = Rest::of(plan, read.titled, steps);
    let texts = |all: Vec<String>| Value::Array(all.into_iter().map(string).collect());
    let sections = |all: Vec<Section>| {
        let each = all.into_iter().map(|section| {
            object(vec![
                ("title", string(section.title)),
                ("text", string(section.text)),
            ])
        });
        Value::Array(each.collect())
    };
    object(vec![
        ("title", string(&read.title)),
        ("goal", string(rest.goal)),
        ("before", sections(rest.before)),
        ("heading", string(rest.heading)),
        ("steps", texts(said)),
        ("details", texts(rest.details)),
        ("after", sections(rest.after)),
    ])
}

pub fn outline(plan: &str) -> Value {
    let read = Read::of(plan);
    drawn(plan, &read, &read.steps())
}

fn placed(plan: &str, from: usize, texts: &[String]) -> Option<Vec<Step>> {
    let page = Page::of(plan);
    let mut at = from;
    let mut found = Vec::new();
    for text in texts {
        let said = |line: &str| {
            let title = heading(line).and_then(|(_, title)| numbered(title));
            let item = || ordered(line).map(|(_, item)| item).or_else(|| bullet(line));
            let words = title.or_else(item)?;
            words.starts_with(text.as_str()).then(|| words.to_string())
        };
        let mut lines = (at..page.lines.len()).filter(|line| !page.fenced[*line]);
        let step = lines.find_map(|line| said(page.lines[line]).map(|text| Step { line, text }))?;
        at = step.line + 1;
        found.push(step);
    }
    Some(found)
}

pub fn outline_of(plan: &str, from: usize, steps: &[String]) -> Value {
    match placed(plan, from, steps) {
        Some(steps) => drawn(plan, &Read::of(plan), &steps),
        None => outline(plan),
    }
}

pub fn refreshed(item: &mut Value) {
    let old = item.get("outline").filter(|outline| {
        text(item, "kind") == "plan" && **outline != Value::Null && outline.get("after").is_none()
    });
    let Some(old) = old else { return };
    let steps = list(old, "steps").iter().filter_map(Value::as_str);
    let steps: Vec<String> = steps.map(str::to_string).collect();
    let plan = text(item, "plan");
    let read = stepped(plan);
    let new = match shown(&read) == steps {
        true => outline(plan),
        false => outline_of(plan, 0, &steps),
    };
    if new != Value::Null {
        set(item, "outline", new);
    }
}

pub fn planned(plan: &str) -> Value {
    item(
        "plan",
        vec![("plan", string(plan)), ("outline", outline(plan))],
    )
}

#[cfg(test)]
mod tests;
