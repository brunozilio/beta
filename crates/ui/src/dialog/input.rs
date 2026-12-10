use super::{Answer, Dialog, shortcuts};
use crate::keys::Key;

const PANEL_PAGE: usize = 10;

impl Dialog {
    pub(super) fn open_key(&mut self, key: &Key) -> Option<Answer> {
        let typing = self.on_other();
        match key {
            Key::Text(text) | Key::Paste(text) if typing => {
                let (text, at) = (text.replace('\n', " "), self.at(self.caret));
                self.typed.as_mut()?.insert_str(at, &text);
                self.caret += text.chars().count();
                Some(None)
            }
            Key::Backspace if typing && self.caret > 0 => {
                self.caret -= 1;
                let at = self.at(self.caret);
                self.typed.as_mut()?.remove(at);
                Some(None)
            }
            Key::Delete if typing && self.caret < self.length() => {
                let at = self.at(self.caret);
                self.typed.as_mut()?.remove(at);
                Some(None)
            }
            Key::Backspace | Key::Delete if typing => Some(None),
            Key::Left | Key::Right | Key::Home | Key::End if typing => {
                self.caret = match key {
                    Key::Left => self.caret.saturating_sub(1),
                    Key::Right => (self.caret + 1).min(self.length()),
                    Key::Home => 0,
                    _ => self.length(),
                };
                Some(None)
            }
            Key::Text(text) if text == " " && self.marked.is_some() => {
                self.toggle(self.selected);
                Some(None)
            }
            Key::Text(text) => Some(self.shortcut(text).and_then(|index| self.jump(index))),
            Key::Enter => Some((!self.picked().is_empty()).then_some(Some(self.selected))),
            _ => None,
        }
    }

    pub(super) fn length(&self) -> usize {
        self.typed
            .as_deref()
            .map_or(0, |typed| typed.chars().count())
    }

    pub(super) fn at(&self, caret: usize) -> usize {
        let typed = self.typed.as_deref().unwrap_or("");
        let found = typed.char_indices().nth(caret);
        found.map_or(typed.len(), |(at, _)| at)
    }

    fn jump(&mut self, index: usize) -> Answer {
        self.selected = index;
        if self.on_other() {
            return None;
        }
        if self.marked.is_some() {
            self.toggle(index);
            return None;
        }
        Some(Some(index))
    }

    pub(super) fn toggle(&mut self, index: usize) {
        if let Some(on) = self
            .marked
            .as_mut()
            .and_then(|marked| marked.get_mut(index))
        {
            *on = !*on;
        }
    }

    fn shortcut(&self, text: &str) -> Option<usize> {
        let first = text.chars().next()?;
        if let Some(digit) = first.to_digit(10) {
            let digit = digit as usize;
            return (1..=self.choices.len()).contains(&digit).then(|| digit - 1);
        }
        let wanted = first.to_ascii_lowercase();
        shortcuts(&self.choices)
            .iter()
            .position(|key| *key == Some(wanted))
    }

    pub(super) fn typed(&mut self, text: &str, visible: &[usize]) -> Answer {
        if let Some(query) = self.search.as_mut() {
            query.push_str(text);
            self.selected = 0;
            return None;
        }
        let first = text.chars().next()?;
        if let Some(digit) = first.to_digit(10) {
            let digit = digit as usize;
            return (1..=visible.len())
                .contains(&digit)
                .then(|| Some(visible[digit - 1]));
        }
        let keys = shortcuts(&self.choices);
        let wanted = first.to_ascii_lowercase();
        keys.iter().position(|key| *key == Some(wanted)).map(Some)
    }

    pub(super) fn scroll_panel(&mut self, key: &Key) -> Answer {
        let last = self.body.len().saturating_sub(1);
        self.scroll = match key {
            Key::Up | Key::WheelUp => self.scroll.saturating_sub(1),
            Key::Down | Key::WheelDown => (self.scroll + 1).min(last),
            Key::PageUp => self.scroll.saturating_sub(PANEL_PAGE),
            Key::PageDown => (self.scroll + PANEL_PAGE).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::Right | Key::Tab => {
                self.turn_to(1);
                return None;
            }
            Key::Left | Key::BackTab => {
                self.turn_to(-1);
                return None;
            }
            Key::Escape | Key::Enter | Key::Interrupt | Key::Eof => return Some(None),
            _ => self.scroll,
        };
        None
    }

    pub(super) fn turn_to(&mut self, step: isize) {
        let count = self.tabs.len();
        if count < 2 {
            return;
        }
        self.tab = (self.tab as isize + step).rem_euclid(count as isize) as usize;
        if let Some((title, body)) = self.tabs.get(self.tab) {
            self.title = title.clone();
            self.body = body.clone();
        }
        self.scroll = 0;
    }
}
