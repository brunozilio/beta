use crate::card::item;
use crate::value::{cut, object, string};
use json::Value;

pub const STEPS: usize = 30;
const FILES: usize = 24;
pub const LONG: usize = 400;
const GOAL: usize = 600;
const PATH: usize = 200;
const STEPPED: [&str; 6] = ["step", "plan", "change", "implement", "approach", "work"];
const GOALED: [&str; 6] = [
    "goal",
    "summary",
    "context",
    "overview",
    "objective",
    "problem",
];
const KINDS: [&str; 40] = [
    "rs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "py", "go", "java", "kt", "cs", "rb", "php",
    "swift", "md", "json", "toml", "yaml", "yml", "sql", "css", "scss", "html", "sh", "mjml",
    "proto", "xml", "txt", "lock", "c", "h", "cpp", "hpp", "vue", "svelte", "gradle", "tsv", "env",
    "graphql",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub line: usize,
    pub text: String,
}

#[derive(Default)]
struct Read {
    title: String,
    goals: Vec<(String, String)>,
    lists: Vec<(String, Vec<Step>)>,
    numbered: Vec<Step>,
    bullets: Vec<(String, Step)>,
    named: Vec<String>,
    files: Vec<String>,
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

fn path(word: &str) -> Option<String> {
    let word = word.trim_matches(|each: char| "`'\"(),;".contains(each));
    let word = word.trim_start_matches("./");
    let word = word.split_once("#L").map_or(word, |(path, _)| path);
    let word = word.trim_end_matches(|each: char| each.is_ascii_digit() || each == ':');
    let bad = word.is_empty() || word.starts_with('-') || word.contains("://");
    if bad || word.contains(|each: char| each.is_whitespace() || "<>=*{}[]$".contains(each)) {
        return None;
    }
    let last = word.rsplit('/').next().unwrap_or(word);
    let (_, kind) = last.rsplit_once('.')?;
    let plain = !kind.is_empty()
        && kind.len() <= 8
        && kind.bytes().all(|each| each.is_ascii_alphanumeric());
    let known = KINDS.contains(&kind.to_lowercase().as_str());
    (plain && (known || word.contains('/'))).then(|| cut(word, PATH))
}

fn quoted(line: &str) -> Vec<String> {
    let pieces = line.split('`').skip(1).step_by(2);
    pieces.filter_map(path).collect()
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
            self.goals.push((section.to_string(), String::new()));
        } else if let Some(text) = bullet(flat).filter(|_| top) {
            self.goals.push((section.to_string(), String::new()));
            self.bullets.push((section.to_string(), step(text)));
            if named(section, &["file"]) {
                let found = quoted(text).into_iter().next();
                let first = text.split_whitespace().next().and_then(path);
                self.named.extend(found.or(first));
            }
        } else if !flat.is_empty()
            && top
            && !flat.starts_with("```")
            && !flat.starts_with('|')
            && !flat.starts_with('>')
        {
            self.goals.push((section.to_string(), flat.to_string()));
        }
        self.files.extend(quoted(line));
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
                if level == 1 && read.title.is_empty() {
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
                read.goals.push((section.clone(), String::new()));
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

    fn goal(&self) -> String {
        let wanted = self
            .goals
            .iter()
            .position(|(section, text)| named(section, &GOALED) && !text.is_empty());
        let first = self.goals.iter().position(|(_, text)| !text.is_empty());
        let Some(start) = wanted.or(first) else {
            return String::new();
        };
        let section = &self.goals[start].0;
        let lines = self.goals[start..]
            .iter()
            .take_while(|(each, text)| each == section && !text.is_empty());
        let joined: Vec<&str> = lines.map(|(_, text)| text.as_str()).collect();
        cut(&joined.join(" "), GOAL)
    }

    fn files(&self) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        for file in self.named.iter().chain(&self.files) {
            if !files.contains(file) && files.len() < FILES {
                files.push(file.clone());
            }
        }
        files
    }
}

pub fn stepped(plan: &str) -> Vec<Step> {
    Read::of(plan).steps()
}

pub fn shown(steps: &[Step]) -> Vec<String> {
    let shown = steps.iter().take(STEPS);
    shown.map(|step| cut(&step.text, LONG)).collect()
}

pub fn outline(plan: &str) -> Value {
    let read = Read::of(plan);
    let steps = shown(&read.steps());
    if steps.is_empty() {
        return Value::Null;
    }
    let texts = |all: Vec<String>| Value::Array(all.into_iter().map(string).collect());
    object(vec![
        ("title", string(&read.title)),
        ("goal", string(read.goal())),
        ("steps", texts(steps)),
        ("files", texts(read.files())),
    ])
}

pub fn planned(plan: &str) -> Value {
    item(
        "plan",
        vec![("plan", string(plan)), ("outline", outline(plan))],
    )
}

#[cfg(test)]
mod tests;
