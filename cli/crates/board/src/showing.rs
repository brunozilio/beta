use crate::fixing::{REPAIR, RESOLVE};
use crate::rewording::{GAP, Work, columns, each_in, lowered, reword, reworded};
use crate::value::{list, object, set, string, text, within};
use crate::web::asked;
use json::Value;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

mod briefed;
mod cutting;
pub(crate) use cutting::left_out;
mod frames;
pub(crate) use frames::EXIT;
mod noting;
pub(crate) use noting::{MEMORY, marked as marked_note};
mod told;

const ENGLISH: &str = "en";
const AGENT: &str = "Agent";
const CONNECTORS: &str = "Connectors";
const KEPT: usize = 20_000;
const MARKS: &[char] = &[' ', '⛁', '⛶', '⛝', '‹', '›', '●', '○', '✓', '•'];
const BETWEEN: &str = " · ";
const UNANSWERED: &str = ": no answer";
const UNKNOWN: &str =
    "A protection of this project wants your answer first. Look at what is asked before accepting.";
const CHOSEN: [&str; 8] = [
    RESOLVE,
    REPAIR,
    "Approved",
    "Dismissed",
    "Keep planning: look again and improve the plan.",
    "Stayed in plan mode",
    "Yes, and manually approve edits",
    "Yes, and use auto mode",
];

type Memo = Mutex<HashMap<(&'static str, String), String>>;

static MEMO: LazyLock<Memo> = LazyLock::new(Memo::default);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Showing(&'static str);

impl Showing {
    pub fn asked(query: &str) -> Showing {
        let language = asked(query, "language");
        let language = language.and_then(|language| words::known(&language));
        Showing(language.unwrap_or_else(words::code))
    }

    pub fn known(language: &str) -> Option<Showing> {
        words::known(language).map(Showing)
    }

    pub fn words(self) -> Value {
        let texts = words::area(self.0, "board").into_iter();
        let texts = texts.map(|(english, said)| (english, Value::String(said)));
        object(vec![
            ("language", string(self.0)),
            ("words", Value::Object(texts.collect())),
        ])
    }

    fn exact(self, words: &str) -> String {
        words::tr_in(self.0, words).to_string()
    }

    pub fn told(self, words: &str) -> String {
        if self.0 == ENGLISH {
            return words.to_string();
        }
        let key = (self.0, words.to_string());
        let mut memo = MEMO.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(said) = memo.get(&key) {
            return said.clone();
        }
        if memo.len() >= KEPT {
            memo.clear();
        }
        let said = words::translate_in(self.0, words);
        memo.insert(key, said.clone());
        said
    }

    fn why(self, words: &str) -> String {
        let known = words::reason(self.0, words);
        known.unwrap_or_else(|| self.exact(UNKNOWN))
    }

    fn printed(self, words: &str) -> String {
        if !words.contains('\n') {
            return self.line(words);
        }
        match self.told(words) {
            whole if whole != words => whole,
            _ => {
                let lines = words.split('\n').map(|line| self.line(line));
                lines.collect::<Vec<_>>().join("\n")
            }
        }
    }

    fn line(self, line: &str) -> String {
        let told = |words: &str| self.told(words);
        if !line.contains(GAP) && !line.contains(BETWEEN) {
            return self.cell(line, &told);
        }
        match columns(line, &|cell| self.cell(cell, &told)) {
            same if same == line => self.told(line),
            said => said,
        }
    }

    fn cell(self, cell: &str, work: Work) -> String {
        if cell.contains(BETWEEN) {
            let parts = cell.split(BETWEEN).map(|part| self.cell(part, work));
            return parts.collect::<Vec<_>>().join(BETWEEN);
        }
        let bare = cell.trim_matches(MARKS);
        let Some(at) = cell.find(bare).filter(|_| !bare.is_empty()) else {
            return cell.to_string();
        };
        let (lead, tail) = (&cell[..at], &cell[at + bare.len()..]);
        format!("{lead}{}{tail}", self.part(bare, work))
    }

    fn part(self, part: &str, work: Work) -> String {
        let said = work(part);
        if said != part {
            return said;
        }
        self.counted(part)
            .or_else(|| lowered(part, work))
            .or_else(|| {
                let (label, value) = part.split_once(": ")?;
                let said = self.exact(label);
                (said != label).then(|| format!("{said}: {value}"))
            })
            .unwrap_or(said)
    }

    fn counted(self, part: &str) -> Option<String> {
        let (count, what) = part.split_once(' ')?;
        if !count.starts_with(|each: char| each.is_ascii_digit()) {
            return None;
        }
        let english = format!("{{}} {what}");
        let said = words::tr_in(self.0, &english);
        (said != english).then(|| said.replacen("{}", count, 1))
    }

    fn answered(self, words: &str) -> String {
        let nothing = self.exact("no answer");
        let line = |line: &str| match line.strip_suffix(UNANSWERED) {
            Some(question) => format!("{question}: {nothing}"),
            None => line.to_string(),
        };
        words.split('\n').map(line).collect::<Vec<_>>().join("\n")
    }

    fn chosen(self, words: &str) -> String {
        match CHOSEN.contains(&words) {
            true => self.exact(words),
            false => words.to_string(),
        }
    }

    fn ask(self, item: &mut Value) {
        reword(item, "reason", &|words| self.why(words));
        match text(item, "ask") {
            "permission" => reword(item, "answer", &|words| self.told(words)),
            "question" => reword(item, "answer", &|words| match words {
                "Dismissed without an answer" => self.exact(words),
                words => self.answered(words),
            }),
            _ => {}
        }
    }

    fn dialog(self, dialog: &mut Value) {
        let told = |words: &str| self.told(words);
        let known = text(dialog, "title") == CONNECTORS;
        let label = |words: &str| match known {
            true => self.told(words),
            false => self.exact(words),
        };
        let labelled = |words: &str| columns(words, &|cell| self.cell(cell, &label));
        for name in ["title", "submit"] {
            reword(dialog, name, &told);
        }
        reworded(dialog, "body", &|words| self.printed(words));
        for name in ["choices", "levels"] {
            reworded(dialog, name, &labelled);
        }
        each_in(dialog, "tabs", |tab| {
            reword(tab, "title", &told);
            reworded(tab, "lines", &|line| self.printed(line));
        });
        each_in(dialog, "fields", |field| {
            if let Value::Array(parts) = field
                && let Some(Value::String(label)) = parts.first_mut()
            {
                *label = told(label);
            }
        });
        each_in(dialog, "steps", |step| {
            let shown = list(step, "choices").iter().map(|choice| match choice {
                Value::String(words) => string(self.exact(words)),
                other => other.clone(),
            });
            let shown = Value::Array(shown.collect());
            set(step, "shown", shown);
            for name in ["header", "title"] {
                reword(step, name, &told);
            }
        });
    }

    fn outcome(self, item: &mut Value) {
        let name = match text(item, "kind") {
            "agent" => AGENT,
            _ => text(item, "name"),
        };
        let words = text(item, "output").trim();
        let failed = text(item, "status") == "failed";
        if let Some(said) = told::outcome(self.0, (name, words), failed) {
            set(item, "told", string(said));
        }
    }

    fn item(self, item: &mut Value) {
        match text(item, "kind") {
            "note" | "error" => reword(item, "text", &|words| self.told(words)),
            "tool" | "agent" => self.outcome(item),
            "console" => reword(item, "text", &|words| self.printed(words)),
            "user" => reword(item, "text", &|words| self.chosen(words)),
            "verdict" => reword(item, "said", &|words| self.chosen(words)),
            "ask" => self.ask(item),
            "dialog" => {
                if let Some(dialog) = within(item, "dialog") {
                    self.dialog(dialog);
                }
            }
            _ => {}
        }
    }

    fn problem(self, words: &str) -> String {
        match words.split_once(": ") {
            Some((service, why)) => format!("{service}: {}", self.told(why)),
            None => self.told(words),
        }
    }

    pub fn shown(self, mut value: Value) -> Value {
        self.show(&mut value);
        value
    }

    fn show(self, value: &mut Value) {
        let root = text(value, "worktree").to_string();
        each_in(value, "items", |item| {
            cutting::bared(item);
            noting::looked(item);
            let brief = briefed::of(self.0, item, &root);
            if self.0 != ENGLISH {
                self.item(item);
            }
            if let Some(brief) = brief {
                brief.put(item);
            }
        });
        each_in(value, "cards", |card| self.show(card));
        for name in ["console", "mine"] {
            if let Some(console) = within(value, name) {
                self.show(console);
            }
        }
        if self.0 != ENGLISH {
            self.around(value);
        }
    }

    fn around(self, value: &mut Value) {
        reword(value, "error", &|words| self.told(words));
        reworded(value, "problems", &|words| self.problem(words));
        if let Some(opinion) = within(value, "opinion") {
            reword(opinion, "error", &|words| self.told(words));
        }
        if let Some(menu) = within(value, "menu") {
            each_in(menu, "entries", |entry| {
                reword(entry, "description", &|words| self.exact(words));
            });
        }
    }
}

#[cfg(test)]
mod tests;
