use super::{AGAIN, Event, Terminal};
use crate::attach;
use crate::complete;
use crate::complete::Completion;
use crate::complete::Kind;
use crate::complete::Sources;
use crate::editor::Line;
use crate::editor::edit;
use crate::editor::vertical;
use crate::keys::Key;
use crate::theme::SHELL;
use std::io::Write;
use std::time::Instant;
use words::tr;

impl<W: Write> Terminal<W> {
    pub(super) fn paste(&mut self, text: &str) {
        let inserted = match attach::image_path(text) {
            Some(path) => match attach::read_image(&path) {
                Ok(image) => self.attachments.image(image),
                Err(e) => {
                    self.flash = Some((e, Instant::now()));
                    return;
                }
            },
            None => self.attachments.paste(text),
        };
        let before = self.line.clone();
        edit(&mut self.line, &Key::Text(inserted));
        self.undo.replaced(before);
    }

    pub(super) fn paste_clipboard_image(&mut self) {
        match (self.clipboard_image)() {
            Ok(Some(image)) => {
                let tag = self.attachments.image(image);
                edit(&mut self.line, &Key::Text(tag));
            }
            Ok(None) => {
                self.flash = Some((tr!("No image in the clipboard").to_string(), Instant::now()))
            }
            Err(e) => self.flash = Some((e, Instant::now())),
        }
    }

    pub(super) fn menu_key(&mut self, found: &Completion, key: &Key) -> Option<Event> {
        let count = found.entries.len();
        let entry = &found.entries[self.menu_index.min(count - 1)];
        match (key, found.kind) {
            (Key::Up, _) => self.menu_index = (self.menu_index + count - 1) % count,
            (Key::Down, _) => self.menu_index = (self.menu_index + 1) % count,
            (Key::Enter, Kind::Command) => return self.submit(&entry.name.clone()),
            (Key::Enter, Kind::Argument) => {
                let line = complete::apply(&self.line, found, entry);
                return self.submit(&line.text);
            }
            _ => {
                self.undo.replaced(self.line.clone());
                self.line = complete::apply(&self.line, found, entry);
                self.menu_index = 0;
            }
        }
        None
    }

    pub(super) fn completion(&self) -> Option<Completion> {
        if self.menu_dismissed {
            return None;
        }
        let sources = Sources {
            commands: &self.menu,
            arguments: &self.arguments,
            known: &self.known,
            symbols: &|path| self.declared(path),
        };
        complete::complete(&self.line, &sources)
    }

    pub(super) fn closed(&self) -> Option<Line> {
        let found = self
            .completion()
            .filter(|found| found.kind == Kind::Mention)?;
        complete::back(&self.line, &found)
    }

    pub(super) fn opened(&self) -> Option<Line> {
        let found = self
            .completion()
            .filter(|found| found.kind == Kind::Mention)?;
        let entry = found.entries.get(self.menu_index)?;
        complete::open(&self.line, &found, entry, &|path| self.declared(path))
    }

    fn declared(&self, path: &str) -> Vec<String> {
        let Ok(mut seen) = self.declared.lock() else {
            return self.symbols.of(path);
        };
        if let Some((cached, names)) = seen.as_ref()
            && cached == path
        {
            return names.clone();
        }
        let names = self.symbols.of(path);
        *seen = Some((path.to_string(), names.clone()));
        names
    }

    pub(super) fn prompt_key(&mut self, key: Key) -> Option<Event> {
        match key {
            Key::Interrupt => self.interrupt(),
            Key::Escape => self.escape(),
            Key::Eof => (self.turn.is_none() && self.line.text.is_empty()).then_some(Event::Eof),
            Key::Enter if self.line.text[..self.line.cursor].ends_with('\\') => {
                edit(&mut self.line, &Key::Backspace);
                edit(&mut self.line, &Key::Newline);
                None
            }
            Key::Enter => {
                let text = self.line.text.clone();
                match self.tell(&text) {
                    Some(told) => told,
                    None => self.submit(&text),
                }
            }
            Key::Up
                if self.turn.is_some() && self.line.text.is_empty() && !self.queued.is_empty() =>
            {
                let last = self.queued.pop().unwrap_or_default();
                self.line = Line::of(&last);
                Some(Event::Unqueue)
            }
            Key::Up if vertical(&mut self.line, true) => None,
            Key::Up => self.row_up(),
            Key::Left if self.line.text.is_empty() && self.viewed().is_none() => {
                Some(Event::Sessions)
            }
            Key::Down if self.line.text.is_empty() && self.focus_down() => None,
            Key::Down if vertical(&mut self.line, false) => None,
            Key::Down => self.row_down(),
            Key::Tab | Key::Right if self.ghost().is_some() => {
                self.take_ghost();
                None
            }
            Key::Tab if self.offered().is_some() => {
                self.take_offer();
                None
            }
            Key::Tab => self.ask(),
            Key::Undo => self.step_back(false),
            Key::Redo => self.step_back(true),
            other => {
                self.edit_line(other);
                None
            }
        }
    }

    pub(super) fn edit_line(&mut self, key: Key) {
        let before = self.line.clone();
        match self.known.step(&self.line, &key) {
            Some(line) if self.shell().is_none() => self.line = line,
            _ => {
                edit(&mut self.line, &key);
            }
        }
        if self.line.cursor == 0 && self.shell().is_some() {
            self.line.cursor = SHELL.len();
        }
        if before.text == self.line.text {
            self.undo.pause();
        } else {
            self.undo.changed(before, &key);
        }
        self.menu_index = 0;
        self.menu_dismissed = false;
    }

    fn step_back(&mut self, redo: bool) -> Option<Event> {
        let line = if redo {
            self.undo.redo(&self.line)
        } else {
            self.undo.undo(&self.line)
        };
        if let Some(line) = line {
            self.line = line;
            self.menu_dismissed = false;
        }
        None
    }

    fn clear_line(&mut self) {
        self.undo.replaced(self.line.clone());
        self.line = Line::default();
    }

    pub(super) fn recall(&mut self, found: Option<String>) -> Option<Event> {
        if let Some(text) = found {
            self.line = Line::of(&text);
            self.menu_dismissed = true;
        }
        None
    }

    pub(super) fn interrupt(&mut self) -> Option<Event> {
        if self.turn.is_some() {
            let again = self.interrupted.is_some_and(|at| at.elapsed() < AGAIN);
            self.quit = again;
            self.interrupted = Some(Instant::now());
            self.flash = Some((
                tr!("Press ctrl+c again to exit").to_string(),
                Instant::now(),
            ));
            Some(Event::Interrupt)
        } else if !self.line.text.is_empty() {
            self.clear_line();
            None
        } else {
            Some(Event::Eof)
        }
    }

    pub(super) fn escape(&mut self) -> Option<Event> {
        if self.completion().is_some() {
            self.menu_dismissed = true;
            return None;
        }
        if self.leave_agent() {
            return None;
        }
        if self.turn.is_some() {
            return Some(Event::Interrupt);
        }
        let again = self.escaped.take().is_some_and(|at| at.elapsed() < AGAIN);
        let empty = self.line.text.is_empty();
        match (again, empty) {
            (true, true) => Some(Event::Rewind),
            (true, false) => {
                self.clear_line();
                None
            }
            (false, _) => {
                self.escaped = Some(Instant::now());
                let hint = if empty {
                    tr!("Press esc again to rewind")
                } else {
                    tr!("Press esc again to clear")
                };
                self.flash = Some((hint.to_string(), Instant::now()));
                None
            }
        }
    }

    pub(super) fn submit(&mut self, text: &str) -> Option<Event> {
        let value = text.trim().to_string();
        self.line = Line::default();
        self.undo.clear();
        self.suggestion.clear();
        self.menu_index = 0;
        self.menu_dismissed = false;
        if value.is_empty() {
            return None;
        }
        self.scroll = 0;
        let sent = self.attachments.expand(&value);
        self.images.extend(self.attachments.take_images(&value));
        if let Err(e) = self.history.add(&sent) {
            self.flash = Some((e, Instant::now()));
        }
        self.shown = Some((sent.clone(), value));
        Some(Event::Line(sent))
    }
}
