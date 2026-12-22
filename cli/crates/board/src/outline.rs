use crate::card::item;
use crate::prompts::STEPS_SECTION;
use crate::value::{cut, object, string};
use json::Value;

mod kept;
mod page;
mod rest;

pub use kept::reread;
pub use page::Page;
use rest::{Rest, Section};

pub const STEPS: usize = 30;
pub const LONG: usize = 400;
const STEPPED: [&str; 7] = [
    "step",
    "steps",
    "change",
    "changes",
    "implementation",
    "implement",
    "approach",
];
const ASIDE: [&str; 6] = ["test", "verif", "check", "valid", "risk", "question"];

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

fn hinted(section: &str) -> bool {
    let lowered = section.to_lowercase();
    let words = lowered.split(|each: char| !each.is_alphanumeric());
    let words: Vec<&str> = words.collect();
    let aside = |word: &&str| ASIDE.iter().any(|start| word.starts_with(start));
    words.iter().any(|word| STEPPED.contains(word)) && !words.iter().any(aside)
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

    fn list(&self, wanted: impl Fn(&str) -> bool) -> Vec<Step> {
        let mut lists = self.lists.iter();
        let found = lists.find(|(section, items)| !items.is_empty() && wanted(section));
        found.map_or(Vec::new(), |(_, items)| items.clone())
    }

    fn dashed(&self, wanted: impl Fn(&str) -> bool) -> Vec<Step> {
        let found = self.bullets.iter().filter(|(section, _)| wanted(section));
        found.map(|(_, step)| step.clone()).collect()
    }

    fn headed(&self) -> Vec<Step> {
        match self.numbered.len() {
            0 | 1 => Vec::new(),
            _ => self.numbered.clone(),
        }
    }

    fn steps(&self) -> Vec<Step> {
        let asked = |section: &str| section == STEPS_SECTION;
        let ways: [&dyn Fn() -> Vec<Step>; 6] = [
            &|| self.list(asked),
            &|| self.dashed(asked),
            &|| self.list(hinted),
            &|| self.headed(),
            &|| self.list(|_| true),
            &|| self.dashed(hinted),
        ];
        let found = ways.iter().map(|way| way());
        found
            .into_iter()
            .find(|steps| !steps.is_empty())
            .unwrap_or_default()
    }
}

pub fn title_of(plan: &str) -> String {
    Read::of(plan).title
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

pub fn planned(plan: &str) -> Value {
    item(
        "plan",
        vec![("plan", string(plan)), ("outline", outline(plan))],
    )
}

#[cfg(test)]
mod tests;
