//! The editor's text and cursor, kept apart from the drawing so it is tested.
//! The cursor is a byte offset that always sits on a char boundary.

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    pub text: String,
    pub cursor: usize,
    /// Where a selection started; the selection runs from it to the cursor.
    pub anchor: Option<usize>,
}

/// What the editor offers to complete at the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completing {
    Command,
    Mention,
}

impl Draft {
    pub fn set(&mut self, text: &str) {
        self.text = text.to_string();
        self.cursor = self.text.len();
        self.anchor = None;
    }

    pub fn take(&mut self) -> String {
        self.cursor = 0;
        self.anchor = None;
        std::mem::take(&mut self.text)
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn insert(&mut self, typed: &str) {
        self.delete_selection();
        self.text.insert_str(self.cursor, typed);
        self.cursor += typed.len();
    }

    pub fn backspace(&mut self) {
        if self.delete_selection() {
            return;
        }
        if let Some(previous) = self.before().chars().next_back() {
            self.cursor -= previous.len_utf8();
            self.text.remove(self.cursor);
        }
    }

    pub fn delete(&mut self) {
        if self.delete_selection() {
            return;
        }
        if self.cursor < self.text.len() {
            self.text.remove(self.cursor);
        }
    }

    pub fn left(&mut self) {
        if let Some(previous) = self.before().chars().next_back() {
            self.cursor -= previous.len_utf8();
        }
    }

    pub fn right(&mut self) {
        if let Some(next) = self.after().chars().next() {
            self.cursor += next.len_utf8();
        }
    }

    pub fn word_left(&mut self) {
        let before = self.before().trim_end();
        let start = before.rfind(char::is_whitespace).map_or(0, |at| at + 1);
        self.cursor = start;
    }

    pub fn word_right(&mut self) {
        let after = self.after();
        let skipped = after.len() - after.trim_start().len();
        let rest = &after[skipped..];
        let word = rest.find(char::is_whitespace).unwrap_or(rest.len());
        self.cursor += skipped + word;
    }

    pub fn home(&mut self) {
        self.cursor = self.before().rfind('\n').map_or(0, |at| at + 1);
    }

    pub fn end(&mut self) {
        self.cursor += self.after().find('\n').unwrap_or(self.after().len());
    }

    pub fn delete_word(&mut self) {
        let end = self.cursor;
        self.word_left();
        self.text.replace_range(self.cursor..end, "");
    }

    pub fn before(&self) -> &str {
        &self.text[..self.cursor]
    }

    pub fn after(&self) -> &str {
        &self.text[self.cursor..]
    }

    /// The word being typed at the cursor when it asks for a completion:
    /// a command at the start of the line, a mention anywhere.
    pub fn completing(&self) -> Option<(Completing, &str)> {
        let before = self.before();
        let start = before.rfind(char::is_whitespace).map_or(0, |at| at + 1);
        let word = &before[start..];
        if let Some(command) = word.strip_prefix('/')
            && start == 0
        {
            return Some((Completing::Command, command));
        }
        word.strip_prefix('@')
            .map(|path| (Completing::Mention, path))
    }

    /// Replaces the word being completed with the chosen one and a space.
    pub fn complete(&mut self, chosen: &str) {
        let start = self
            .before()
            .rfind(char::is_whitespace)
            .map_or(0, |at| at + 1);
        let sigil = &self.text[start..start + 1];
        let replaced = format!("{sigil}{chosen} ");
        self.text.replace_range(start..self.cursor, &replaced);
        self.cursor = start + replaced.len();
    }
}

#[cfg(test)]
mod tests;
