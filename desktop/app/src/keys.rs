//! The keyboard: developers live on it, so every decision has a key.

use crate::gate::decide;
use crate::palette::Palette;
use crate::root::Root;
use desk::{Answer, Pending, Verdict};
use gpui::{Context, KeyDownEvent, Window};

impl Root {
    pub fn key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let command = stroke.modifiers.secondary(cx);
        let key = stroke.key.as_str();
        if command && self.shortcut(key, cx) {
            cx.notify();
            return;
        }
        if self.palette.is_some() {
            self.palette_key(key, stroke.key_char.as_deref());
        } else if !self.decision_key(key, command, cx) {
            self.edit_key(
                key,
                stroke.modifiers.shift,
                command,
                stroke.key_char.as_deref(),
            );
        }
        cx.notify();
    }

    fn shortcut(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        match key {
            "k" => {
                self.palette = match self.palette {
                    Some(_) => None,
                    None => Some(Palette::default()),
                };
            }
            "v" => {
                let pasted = cx.read_from_clipboard().and_then(|item| item.text());
                self.draft.push_str(&pasted.unwrap_or_default());
            }
            "w" => self.close(self.active),
            "backspace" => self.draft.clear(),
            "enter" if self.reviewing() => decide(self, Verdict::Bypass, cx),
            digit if digit.len() == 1 && digit.chars().all(|each| ('1'..='9').contains(&each)) => {
                let at = digit.parse::<usize>().unwrap_or(1) - 1;
                if at < self.tabs.len() {
                    self.active = at;
                }
            }
            _ => return false,
        }
        true
    }

    fn palette_key(&mut self, key: &str, typed: Option<&str>) {
        let count = self.actions().len();
        let Some(palette) = self.palette.as_mut() else {
            return;
        };
        match key {
            "escape" => self.palette = None,
            "up" => palette.selected = palette.selected.saturating_sub(1),
            "down" => palette.selected = (palette.selected + 1).min(count.saturating_sub(1)),
            "backspace" => {
                palette.query.pop();
                palette.selected = 0;
            }
            "enter" => {
                let chosen = palette.selected;
                if let Some((_, _, action)) = self.actions().into_iter().nth(chosen) {
                    self.run(action);
                }
            }
            _ => {
                if let Some(typed) = typed {
                    palette.query.push_str(typed);
                    palette.selected = 0;
                }
            }
        }
    }

    /// Keys that answer what waits at the front of the session; true when one did.
    fn decision_key(&mut self, key: &str, command: bool, cx: &mut Context<Self>) -> bool {
        if self.trust.is_some() {
            match key {
                "enter" | "y" => self.trusted(true),
                "escape" | "n" => self.trusted(false),
                _ => {}
            }
            return true;
        }
        let empty = self.draft.is_empty();
        let Some(front) = self.tab().and_then(|tab| tab.pending.front()) else {
            return false;
        };
        match (front, key) {
            (Pending::Approve { .. }, "y") if empty => self.answer(Answer::Yes),
            (Pending::Approve { .. }, "a") if empty => self.answer(Answer::Always),
            (Pending::Approve { .. }, "n" | "escape") if empty => self.answer(Answer::No),
            (Pending::Ask { questions, .. }, digit)
                if empty
                    && !command
                    && digit.len() == 1
                    && digit.chars().all(|each| each.is_ascii_digit()) =>
            {
                let multi = questions
                    .get(self.tab().map_or(0, |tab| tab.choosing.question))
                    .is_some_and(|question| question.multi);
                let index = digit.parse::<usize>().unwrap_or(1).saturating_sub(1);
                if let Some(tab) = self.tab_mut() {
                    tab.toggle(index, multi);
                }
            }
            (Pending::Ask { questions, .. }, "tab") => {
                let count = questions.len().max(1);
                let next = (self.tab().map_or(0, |tab| tab.choosing.question) + 1) % count;
                self.switch_question(next);
            }
            (Pending::Ask { .. }, "enter") => self.submit_answers(),
            (Pending::Ask { .. } | Pending::Review { .. }, "escape") => {
                if let Some(tab) = self.tab_mut() {
                    tab.dismiss();
                }
            }
            (Pending::Review { .. }, "enter") if !empty => {
                let asked = std::mem::take(&mut self.draft);
                decide(self, Verdict::Change(asked), cx);
            }
            _ => return false,
        }
        true
    }

    fn answer(&mut self, answer: Answer) {
        if let Some(tab) = self.tab_mut() {
            tab.approve(answer);
        }
    }

    fn edit_key(&mut self, key: &str, shift: bool, command: bool, typed: Option<&str>) {
        match key {
            "enter" if shift => self.draft.push('\n'),
            "enter" => self.submit(),
            "backspace" => {
                self.draft.pop();
            }
            "escape" => {
                if let Some(handle) = self.tab().and_then(|tab| tab.handle.as_ref()) {
                    handle.interrupt();
                }
            }
            "up" if self.draft.is_empty() || self.recalled.is_some() => self.recall(true),
            "down" if self.recalled.is_some() => self.recall(false),
            _ if command => {}
            _ => {
                if let Some(typed) = typed.filter(|typed| !typed.chars().any(char::is_control)) {
                    self.draft.push_str(typed);
                    self.recalled = None;
                }
            }
        }
    }

    fn submit(&mut self) {
        let line = std::mem::take(&mut self.draft);
        self.recalled = None;
        if let Some(tab) = self.tab_mut() {
            tab.send(&line);
        }
    }

    fn recall(&mut self, older: bool) {
        let Some(tab) = self.tab() else {
            return;
        };
        let count = tab.history.len();
        if count == 0 {
            return;
        }
        let at = match (self.recalled, older) {
            (None, _) => count - 1,
            (Some(at), true) => at.saturating_sub(1),
            (Some(at), false) if at + 1 >= count => {
                self.recalled = None;
                self.draft.clear();
                return;
            }
            (Some(at), false) => at + 1,
        };
        self.draft = tab.history[at].clone();
        self.recalled = Some(at);
    }
}
