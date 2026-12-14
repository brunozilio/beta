mod checklist;
mod draw;
mod fills;
mod form;
mod input;
mod loading;
mod review;
mod scrolled;
mod tabs;
mod touch;
mod typing;

pub use form::{Field, Filled, Step};

use super::keys::Key;
use super::safe;
use super::slider::Slider;
use form::Form;
use scrolled::Scrolled;
use std::cell::Cell;
use std::time::Instant;

fn other() -> &'static str {
    words::tr!("Other")
}

fn safe_rows(rows: &[String]) -> Vec<String> {
    rows.iter().map(|row| safe::styled(row)).collect()
}

pub const CARET: char = '\u{1}';

pub type Answer = Option<Option<usize>>;

pub type Tab = (String, Vec<String>);

pub struct Dialog {
    pub title: String,
    pub body: Vec<String>,
    pub choices: Vec<String>,
    pub previews: Vec<Vec<String>>,
    pub selected: usize,
    pub search: Option<String>,
    pub hints: Vec<String>,
    pub marked: Option<Vec<bool>>,
    pub typed: Option<String>,
    pub panel: bool,
    pub plan: bool,
    pub scroll: usize,
    pub secret: bool,
    pub optional: bool,
    pub turned: isize,
    turns: Vec<bool>,
    buttons: usize,
    tabs: Vec<Tab>,
    tab: usize,
    slider: Option<Slider>,
    scrolled: Option<Scrolled>,
    form: Option<Box<Form>>,
    fills: Vec<(String, String)>,
    filling: Option<usize>,
    since: Option<Instant>,
    armed: Option<Instant>,
    caret: usize,
    view: Cell<usize>,
    spot: Cell<Option<(usize, usize)>>,
    reach: Cell<(usize, usize)>,
}

impl Dialog {
    pub fn new(title: &str, body: &[&str], choices: &[&str]) -> Dialog {
        Dialog {
            title: safe::styled(title),
            body: body.iter().map(|line| safe::styled(line)).collect(),
            choices: choices.iter().map(|choice| safe::styled(choice)).collect(),
            previews: Vec::new(),
            selected: 0,
            search: None,
            hints: Vec::new(),
            marked: None,
            typed: None,
            panel: false,
            plan: false,
            scroll: 0,
            secret: false,
            optional: false,
            turned: 0,
            turns: Vec::new(),
            buttons: 0,
            tabs: Vec::new(),
            tab: 0,
            slider: None,
            scrolled: None,
            form: None,
            fills: Vec::new(),
            filling: None,
            since: None,
            armed: None,
            caret: 0,
            view: Cell::new(0),
            spot: Cell::new(None),
            reach: Cell::new((0, 0)),
        }
    }

    pub fn panel(tabs: Vec<Tab>) -> Dialog {
        let tabs: Vec<Tab> = tabs
            .iter()
            .map(|(title, body)| (safe::styled(title), safe_rows(body)))
            .collect();
        let (title, body) = tabs.first().cloned().unwrap_or_default();
        let mut dialog = Dialog::new(&title, &[], &[]);
        dialog.body = body;
        dialog.panel = true;
        dialog.tabs = tabs;
        dialog
    }

    pub fn opened_at(mut self, tab: usize) -> Dialog {
        if let Some((title, body)) = self.tabs.get(tab).cloned() {
            self.tab = tab;
            self.title = title;
            self.body = body;
        }
        self
    }

    pub fn guarded(mut self, armed: Instant) -> Dialog {
        self.armed = Some(armed);
        self
    }

    pub fn held(&self, now: Instant) -> bool {
        self.armed.is_some_and(|armed| now < armed)
    }

    pub(super) fn lettered(&self) -> Vec<Option<char>> {
        match self.armed {
            Some(_) => vec![None; self.choices.len()],
            None => shortcuts(&self.choices),
        }
    }

    pub fn slider(slider: Slider) -> Dialog {
        let mut dialog = Dialog::new(&slider.title, &[], &[]);
        dialog.slider = Some(slider);
        dialog
    }

    pub fn open_ended(mut self, hints: &[&str], multi: bool) -> Dialog {
        self.hints = hints.iter().map(|hint| safe::styled(hint)).collect();
        if multi {
            self.marked = Some(vec![false; self.choices.len()]);
        }
        self.choices.push(other().to_string());
        self.typed = Some(String::new());
        self
    }

    fn telling(mut self, label: &str) -> Dialog {
        self = self.open_ended(&[], false);
        if let Some(last) = self.choices.last_mut() {
            *last = label.to_string();
        }
        self
    }

    pub(super) fn other_name(&self) -> &str {
        self.choices.last().map_or(other(), String::as_str)
    }

    pub fn secret(title: &str) -> Dialog {
        let mut dialog = Dialog::new(title, &[], &[]).open_ended(&[], false);
        dialog.secret = true;
        dialog
    }

    pub fn searchable(mut self, previews: Vec<Vec<String>>) -> Dialog {
        self.previews = previews.iter().map(|rows| safe_rows(rows)).collect();
        self.search = Some(String::new());
        self
    }

    pub fn turning(mut self, turns: &[bool]) -> Dialog {
        self.turns = turns.to_vec();
        self
    }

    pub(super) fn turns(&self) -> bool {
        self.turns.contains(&true)
    }

    fn turn(&mut self, step: isize, visible: &[usize]) -> Answer {
        let &index = visible.get(self.selected)?;
        if !self.turns.get(index).copied().unwrap_or(false) {
            return None;
        }
        self.turned = step;
        Some(Some(index))
    }

    pub(super) fn field(&self) -> bool {
        self.typed.is_some() && self.choices.len() == 1
    }

    pub(super) fn on_other(&self) -> bool {
        self.typed.is_some() && self.selected + 1 == self.choices.len()
    }

    pub fn picked(&self) -> Vec<String> {
        let typed = self
            .typed
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        let Some(marked) = &self.marked else {
            if self.on_other() {
                return typed.into_iter().collect();
            }
            return self
                .choices
                .get(self.selected)
                .cloned()
                .into_iter()
                .collect();
        };
        let mut out: Vec<String> = marked
            .iter()
            .zip(&self.choices)
            .filter(|(on, _)| **on)
            .map(|(_, choice)| choice.clone())
            .collect();
        out.extend(typed);
        out
    }

    pub fn visible(&self) -> Vec<usize> {
        let Some(query) = self.search.as_deref().filter(|query| !query.is_empty()) else {
            return (0..self.choices.len()).collect();
        };
        let query = query.to_lowercase();
        (0..self.choices.len())
            .filter(|&index| self.choices[index].to_lowercase().contains(&query))
            .collect()
    }

    pub fn answer(&mut self, key: &Key) -> Answer {
        if let Some(form) = self.form.as_mut() {
            return form.answer(key);
        }
        if let Some(slider) = self.slider.as_mut() {
            return slider.answer(key);
        }
        if self.panel {
            return self.scroll_panel(key);
        }
        if let Some(answer) = self.scrolled_key(key) {
            return answer;
        }
        if let Some(answer) = self.checklist_key(key) {
            return answer;
        }
        if self.plan
            && let Some(answer) = self.review_key(key)
        {
            return answer;
        }
        if let Some(answer) = self.fill_key(key) {
            return answer;
        }
        if self.typed.is_some()
            && let Some(answer) = self.open_key(key)
        {
            return answer;
        }
        let visible = self.visible();
        match key {
            Key::Text(text) => self.typed(text, &visible),
            Key::Backspace | Key::KillWord | Key::KillBefore | Key::Paste(_) => self.searched(key),
            Key::Up | Key::WheelUp(..) if !visible.is_empty() => {
                self.selected = (self.selected + visible.len() - 1) % visible.len();
                None
            }
            Key::Down | Key::WheelDown(..) if !visible.is_empty() => {
                self.selected = (self.selected + 1) % visible.len();
                None
            }
            Key::Left => self.turn(-1, &visible),
            Key::Right => self.turn(1, &visible),
            Key::Enter => visible.get(self.selected).map(|&index| Some(index)),
            Key::Escape if self.search.as_ref().is_some_and(|query| !query.is_empty()) => {
                self.search = Some(String::new());
                None
            }
            Key::Escape | Key::Interrupt | Key::Eof => Some(None),
            _ => None,
        }
    }
}

pub fn shortcuts(choices: &[String]) -> Vec<Option<char>> {
    let firsts: Vec<Option<char>> = choices
        .iter()
        .map(|choice| {
            choice
                .chars()
                .next()
                .map(|c| c.to_ascii_lowercase())
                .filter(char::is_ascii_alphabetic)
        })
        .collect();
    firsts
        .iter()
        .map(|first| {
            first.filter(|c| firsts.iter().filter(|other| **other == Some(*c)).count() == 1)
        })
        .collect()
}

#[cfg(test)]
mod tests;
