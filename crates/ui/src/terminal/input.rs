use super::clipboard;
use super::{
    AGAIN, CLEAR_HINT, CLICK_SLACK, EXIT_HINT, Event, GUTTER, Input, NO_IMAGE, REWIND_HINT,
    TEXT_INDENT, Terminal, WHEEL_ROWS, echo_text, ordered, plain_answer, selected_text,
};
use crate::attach;
use crate::attach::Image;
use crate::complete;
use crate::complete::Completion;
use crate::complete::Kind;
use crate::complete::Sources;
use crate::editor::Line;
use crate::editor::edit;
use crate::keys::Key;
use crate::theme;
use crate::theme::Shade;
use std::io;
use std::io::Write;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;
use std::time::Instant;

impl<W: Write> Terminal<W> {
    pub fn read_line(&mut self) -> Result<Option<String>, String> {
        self.emit("> ")?;
        let stdin = io::stdin();
        let mut input = stdin.lock();
        plain_answer(&mut input)
    }

    pub fn prompt(&mut self, hint: &str) -> Result<(), String> {
        self.end_stream()?;
        self.hint = hint.to_string();
        self.start()?;
        self.refresh()
    }

    pub fn take_images(&mut self) -> Vec<Image> {
        std::mem::take(&mut self.images)
    }

    pub fn echo(&mut self, text: &str) -> Result<(), String> {
        let shown = match self.shown.take() {
            Some((sent, shown)) if sent == text => shown,
            _ => text.to_string(),
        };
        let echo = echo_text(
            &self.theme,
            &shown,
            self.columns().saturating_sub(TEXT_INDENT),
        );
        self.print(&echo)
    }

    pub fn poll_event(&mut self) -> Result<Event, String> {
        self.start()?;
        if self.quit && self.turn.is_none() {
            return Ok(Event::Eof);
        }
        loop {
            match self.keys.as_ref().map(Receiver::try_recv) {
                Some(Ok(key)) => {
                    let event = self.on_key(key);
                    self.refresh()?;
                    if let Some(event) = event {
                        return Ok(event);
                    }
                }
                Some(Err(TryRecvError::Empty)) => {
                    if self.drawn.elapsed() >= self.pace() {
                        self.refresh()?;
                    }
                    return Ok(Event::Tick);
                }
                _ => return Ok(Event::Eof),
            }
        }
    }

    pub(super) fn receive(&self, wait: Duration) -> Input {
        match self.keys.as_ref().map(|keys| keys.recv_timeout(wait)) {
            Some(Ok(key)) => Input::Key(key),
            Some(Err(RecvTimeoutError::Timeout)) => Input::Idle,
            _ => Input::Closed,
        }
    }

    pub(super) fn scrolled(&mut self, key: &Key) -> bool {
        let room = self.room(self.input_box().len());
        let page = room.saturating_sub(1).max(1);
        let most = self.transcript.len().saturating_sub(room);
        self.scroll = match key {
            Key::PageUp => (self.scroll + page).min(most),
            Key::WheelUp => (self.scroll + WHEEL_ROWS).min(most),
            Key::PageDown => self.scroll.saturating_sub(page),
            Key::WheelDown => self.scroll.saturating_sub(WHEEL_ROWS),
            _ => return false,
        };
        true
    }

    pub(super) fn selected(&mut self, key: &Key) -> bool {
        let inside = |column: &usize| column.saturating_sub(GUTTER);
        match (key, self.selection) {
            (Key::Press(row, column), _) => {
                let at = (*row, inside(column));
                self.selection = Some((at, at));
            }
            (Key::Drag(row, column), Some((anchor, _))) => {
                self.selection = Some((anchor, (*row, inside(column))));
            }
            (Key::Release(row, column), Some((anchor, _))) => {
                let at = (*row, inside(column));
                self.selection = Some((anchor, at));
                let click = anchor.0 == at.0 && anchor.1.abs_diff(at.1) <= CLICK_SLACK;
                if click && self.dialog.is_none() && self.expand_clicked(*row) {
                    self.selection = None;
                    return true;
                }
                self.copy_selection();
            }
            (Key::Drag(..) | Key::Release(..), None) | (Key::Unknown, _) => {}
            _ => return false,
        }
        true
    }

    pub(super) fn copy_selection(&mut self) {
        let Some((from, to)) = self.selection.map(ordered) else {
            return;
        };
        let text = selected_text(&self.layout(), from, to);
        if from == to || text.is_empty() {
            self.selection = None;
            return;
        }
        (self.copy)(&text);
        self.outbox.push_str(&clipboard::osc52(&text));
        let count = theme::plural(text.chars().count(), "character");
        self.flash = Some((format!("Copied {count}"), Instant::now()));
    }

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
        edit(&mut self.line, &Key::Text(inserted));
    }

    pub(super) fn paste_clipboard_image(&mut self) {
        match (self.clipboard_image)() {
            Ok(Some(image)) => {
                let tag = self.attachments.image(image);
                edit(&mut self.line, &Key::Text(tag));
            }
            Ok(None) => self.flash = Some((NO_IMAGE.to_string(), Instant::now())),
            Err(e) => self.flash = Some((e, Instant::now())),
        }
    }

    pub(super) fn special_key(&mut self, key: &Key) -> Option<Option<Event>> {
        match key {
            Key::Background { light } => self.shade(*light),
            Key::BackTab => {
                self.mode = (self.mode + 1) % self.modes.len().max(1);
                return Some(Some(Event::CycleMode(self.mode)));
            }
            Key::Paste(text) => self.paste(text),
            Key::PasteImage => self.paste_clipboard_image(),
            Key::Expand => self.expand(),
            _ => return None,
        }
        Some(None)
    }

    pub(super) fn shade(&mut self, light: bool) {
        let shade = if light { Shade::Light } else { Shade::Dark };
        self.theme = self.theme.with_shade(shade);
    }

    pub(super) fn on_key(&mut self, key: Key) -> Option<Event> {
        if let Some(event) = self.special_key(&key) {
            return event;
        }
        if self.scrolled(&key) || self.selected(&key) {
            return None;
        }
        self.selection = None;
        match self.completion() {
            Some(found) if matches!(key, Key::Tab | Key::Enter | Key::Up | Key::Down) => {
                self.menu_key(&found, &key)
            }
            _ => self.prompt_key(key),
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
            files: &self.files,
        };
        complete::complete(&self.line, &sources)
    }

    pub(super) fn prompt_key(&mut self, key: Key) -> Option<Event> {
        match key {
            Key::Interrupt => self.interrupt(),
            Key::Escape => self.escape(),
            Key::Eof => (self.turn.is_none() && self.line.text.is_empty()).then_some(Event::Eof),
            Key::Enter => {
                let text = self.line.text.clone();
                self.submit(&text)
            }
            Key::Up
                if self.turn.is_some() && self.line.text.is_empty() && !self.queued.is_empty() =>
            {
                let last = self.queued.pop().unwrap_or_default();
                self.line = Line::of(&last);
                Some(Event::Unqueue)
            }
            Key::Up => {
                let found = self.history.older(&self.line.text);
                self.recall(found)
            }
            Key::Down => {
                let found = self.history.newer();
                self.recall(found)
            }
            Key::Tab => None,
            other => {
                edit(&mut self.line, &other);
                self.menu_index = 0;
                self.menu_dismissed = false;
                None
            }
        }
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
            self.flash = Some((EXIT_HINT.to_string(), Instant::now()));
            Some(Event::Interrupt)
        } else if !self.line.text.is_empty() {
            self.line = Line::default();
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
        if self.turn.is_some() {
            return Some(Event::Interrupt);
        }
        let again = self.escaped.take().is_some_and(|at| at.elapsed() < AGAIN);
        let empty = self.line.text.is_empty();
        match (again, empty) {
            (true, true) => Some(Event::Rewind),
            (true, false) => {
                self.line = Line::default();
                None
            }
            (false, _) => {
                self.escaped = Some(Instant::now());
                let hint = if empty { REWIND_HINT } else { CLEAR_HINT };
                self.flash = Some((hint.to_string(), Instant::now()));
                None
            }
        }
    }

    pub(super) fn submit(&mut self, text: &str) -> Option<Event> {
        let value = text.trim().to_string();
        self.line = Line::default();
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
