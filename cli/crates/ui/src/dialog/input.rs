use super::{Answer, Dialog};
use crate::editor::{Line, edit};
use crate::keys::Key;

const PANEL_PAGE: usize = 10;

impl Dialog {
    pub(super) fn open_key(&mut self, key: &Key) -> Option<Answer> {
        if self.on_other()
            && let Some(answer) = self.edit_typed(key)
        {
            return Some(answer);
        }
        match key {
            Key::Backspace | Key::Delete if self.on_other() => Some(None),
            Key::Text(text) if text == " " && self.marked.is_some() => {
                self.toggle(self.selected);
                Some(None)
            }
            Key::Text(text) => Some(self.shortcut(text).and_then(|index| self.jump(index))),
            Key::Enter => {
                Some((self.optional || !self.picked().is_empty()).then_some(Some(self.selected)))
            }
            _ => None,
        }
    }

    fn edit_typed(&mut self, key: &Key) -> Option<Answer> {
        let key = match key {
            Key::Text(text) | Key::Paste(text) => Key::Text(text.replace('\n', " ")),
            Key::Newline => return None,
            other => other.clone(),
        };
        let cursor = match self.secret {
            true => self.at(self.length()),
            false => self.at(self.caret),
        };
        let typed = self.typed.as_mut()?;
        let mut line = Line {
            text: std::mem::take(typed),
            cursor,
        };
        let before = line.text.len();
        let edited = edit(&mut line, &key);
        if self.secret {
            let erased = line.text.len() < before;
            line = Line::of(if erased { "" } else { &line.text });
        }
        self.caret = line.text[..line.cursor].chars().count();
        *typed = line.text;
        edited.then_some(None)
    }

    pub(super) fn searched(&mut self, key: &Key) -> Answer {
        let query = self.search.as_mut()?;
        let key = match key {
            Key::Paste(text) => Key::Text(text.replace(['\r', '\n'], "")),
            other => other.clone(),
        };
        let mut line = Line::of(&std::mem::take(query));
        edit(&mut line, &key);
        *query = line.text;
        self.selected = 0;
        None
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
        self.lettered().iter().position(|key| *key == Some(wanted))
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
        let keys = self.lettered();
        let wanted = first.to_ascii_lowercase();
        keys.iter().position(|key| *key == Some(wanted)).map(Some)
    }

    pub(super) fn scroll_panel(&mut self, key: &Key) -> Answer {
        let last = self.body.len().saturating_sub(1);
        self.scroll = match key {
            Key::Up | Key::WheelUp(..) => self.scroll.saturating_sub(1),
            Key::Down | Key::WheelDown(..) => (self.scroll + 1).min(last),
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
