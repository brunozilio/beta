//! The keyboard: developers live on it, so every decision has a key.

use crate::gate::decide;
use crate::palette::Palette;
use crate::root::Root;
use desk::{Answer, Pending, Verdict};
use gpui::{ClipboardEntry, Context, KeyDownEvent, Window};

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
        } else if !self.decision_key(key, command, cx) && !self.suggestion_key(key) {
            let word = stroke.modifiers.alt;
            self.edit_key(
                key,
                (stroke.modifiers.shift, word, command),
                stroke.key_char.as_deref(),
            );
            if matches!(
                self.draft.completing(),
                Some((desk::draft::Completing::Mention, _))
            ) {
                self.know_files();
            }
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
            "v" => self.paste(cx),
            "w" => self.close(self.active),
            "\\" => self.toggle_split(),
            "d" => self.side_by_side = !self.side_by_side,
            "backspace" => {
                self.draft.home();
                let line_start = self.draft.cursor;
                let text = self.draft.take();
                self.draft.set(&text[..line_start]);
            }
            "left" => self.draft.home(),
            "right" => self.draft.end(),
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

    /// Text goes to the editor; an image goes with the next line, as in the terminal.
    fn paste(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        for entry in item.entries() {
            match entry {
                ClipboardEntry::String(text) => self.draft.insert(text.text()),
                ClipboardEntry::Image(image) => {
                    if let Some(handle) = self.tab().and_then(|tab| tab.handle.as_ref()) {
                        handle.attach(image.format.mime_type(), image.bytes.clone());
                    }
                }
                ClipboardEntry::ExternalPaths(paths) => {
                    let named: Vec<String> = paths
                        .paths()
                        .iter()
                        .map(|path| format!("@{}", path.display()))
                        .collect();
                    self.draft.insert(&named.join(" "));
                }
            }
        }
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
                let question = self.tab().map_or(0, |tab| tab.choosing.question);
                let multi = questions.get(question).is_some_and(|asked| asked.multi);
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
            (Pending::Sheet { tabs, .. }, "left" | "right" | "tab") => {
                let count = tabs.len().max(1);
                self.sheet_page = match key {
                    "left" => (self.sheet_page + count - 1) % count,
                    _ => (self.sheet_page + 1) % count,
                };
            }
            (Pending::Sheet { .. }, "escape" | "enter" | "q") => self.dismiss(),
            (Pending::Ask { .. } | Pending::Review { .. }, "escape") => self.dismiss(),
            (Pending::Review { .. }, "enter") if !empty => {
                let asked = self.draft.take();
                decide(self, Verdict::Change(asked), cx);
            }
            _ => return false,
        }
        true
    }

    fn dismiss(&mut self) {
        self.sheet_page = 0;
        if let Some(tab) = self.tab_mut() {
            tab.dismiss();
        }
    }

    /// While a / or @ word is typed, the arrows choose and tab or enter complete.
    fn suggestion_key(&mut self, key: &str) -> bool {
        let count = self.suggestions().len();
        if count == 0 || self.unsuggested {
            return false;
        }
        match key {
            "up" => self.suggested = self.suggested.saturating_sub(1),
            "down" => self.suggested = (self.suggested + 1).min(count - 1),
            "tab" | "enter" => {
                if let Some((chosen, _)) = self.suggestions().into_iter().nth(self.suggested) {
                    self.draft.complete(&chosen);
                }
                self.suggested = 0;
            }
            "escape" => self.unsuggested = true,
            _ => return false,
        }
        true
    }

    fn answer(&mut self, answer: Answer) {
        if let Some(tab) = self.tab_mut() {
            tab.approve(answer);
        }
    }

    fn edit_key(
        &mut self,
        key: &str,
        (shift, word, command): (bool, bool, bool),
        typed: Option<&str>,
    ) {
        let draft = &mut self.draft;
        match key {
            "enter" if shift => draft.insert("\n"),
            "enter" => self.submit(),
            "backspace" if word => draft.delete_word(),
            "backspace" => draft.backspace(),
            "delete" => draft.delete(),
            "left" if word => draft.word_left(),
            "right" if word => draft.word_right(),
            "left" => draft.left(),
            "right" => draft.right(),
            "home" => draft.home(),
            "end" => draft.end(),
            "escape" => {
                if let Some(handle) = self.tab().and_then(|tab| tab.handle.as_ref()) {
                    handle.interrupt();
                }
            }
            "up" if draft.is_empty() || self.recalled.is_some() => self.recall(true),
            "down" if self.recalled.is_some() => self.recall(false),
            _ if command => {}
            _ => {
                if let Some(typed) = typed.filter(|typed| !typed.chars().any(char::is_control)) {
                    self.draft.insert(typed);
                    self.recalled = None;
                    self.unsuggested = false;
                    self.suggested = 0;
                }
            }
        }
    }

    fn submit(&mut self) {
        let line = self.draft.take();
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
                self.draft.take();
                return;
            }
            (Some(at), false) => at + 1,
        };
        let line = tab.history[at].clone();
        self.draft.set(&line);
        self.recalled = Some(at);
    }
}
