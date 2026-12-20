use super::reader::plain_answer;
use super::{Event, Input, TEXT_INDENT, Terminal, WHEEL_ROWS};
use crate::attach::Image;
use crate::keys::Key;
use crate::safe;
use crate::theme::Shade;
use std::io;
use std::io::Write;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

impl<W: Write> Terminal<W> {
    pub fn read_line(&mut self) -> Result<Option<String>, String> {
        self.emit("> ")?;
        let stdin = io::stdin();
        let mut input = stdin.lock();
        plain_answer(&mut input)
    }

    pub fn prompt(&mut self, hint: &str, model: &str) -> Result<(), String> {
        self.end_stream()?;
        self.hint = safe::styled(hint);
        self.model = safe::text(model);
        self.start()?;
        self.refresh()
    }

    pub fn suggest(&mut self, text: &str) -> Result<(), String> {
        self.suggestion = safe::text(text);
        self.refresh()
    }

    pub fn set_hint(&mut self, hint: &str, model: &str) {
        self.hint = safe::styled(hint);
        self.model = safe::text(model);
    }

    pub fn context(&mut self, hint: &str) -> Result<(), String> {
        let hint = safe::styled(hint);
        if self.hint == hint {
            return Ok(());
        }
        self.hint = hint;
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
        let (theme, known) = (self.theme, self.known.clone());
        self.print_laid(Arc::new(move |columns| {
            let room = columns.saturating_sub(TEXT_INDENT);
            crate::theme::echo_with(&theme, &shown, &known, room)
        }))
    }

    pub fn poll_event(&mut self) -> Result<Event, String> {
        self.closed.forget();
        self.start()?;
        if self.kept.take().is_some() {
            self.refresh()?;
        }
        if self.quit && self.turn.is_none() && !self.mirror {
            return Ok(Event::Eof);
        }
        loop {
            match self.keys.as_ref().map(Receiver::try_recv) {
                Some(Ok(key)) => {
                    self.titled.telling.took(&key);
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
                    return Ok(self.drafted().unwrap_or(Event::Tick));
                }
                _ => return Ok(Event::Eof),
            }
        }
    }

    pub(super) fn receive(&self, wait: Duration) -> Input {
        match self.keys.as_ref().map(|keys| keys.recv_timeout(wait)) {
            Some(Ok(key)) => {
                self.titled.telling.took(&key);
                Input::Key(key)
            }
            Some(Err(RecvTimeoutError::Timeout)) => Input::Idle,
            _ => Input::Closed,
        }
    }

    pub(super) fn scrolled(&mut self, key: &Key) -> bool {
        let room = self.room(self.input_box().len());
        let page = room.saturating_sub(1).max(1);
        let most = self.transcript.len().saturating_sub(room);
        let delta = match key {
            Key::PageUp => page as isize,
            Key::WheelUp(..) => WHEEL_ROWS as isize,
            Key::PageDown => -(page as isize),
            Key::WheelDown(..) => -(WHEEL_ROWS as isize),
            _ => return false,
        };
        if self.agent_scrolled(room, delta) {
            return true;
        }
        self.scroll = match key {
            Key::PageUp => (self.scroll + page).min(most),
            Key::WheelUp(..) => (self.scroll + WHEEL_ROWS).min(most),
            Key::PageDown => self.scroll.saturating_sub(page),
            Key::WheelDown(..) => self.scroll.saturating_sub(WHEEL_ROWS),
            _ => return false,
        };
        true
    }

    pub(super) fn special_key(&mut self, key: &Key) -> Option<Option<Event>> {
        match key {
            Key::Background { light } => self.shade(*light),
            Key::Resize { columns, rows } => {
                self.screen.redraw(*columns, *rows);
                self.reflow();
            }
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
        if let Some(event) = self.glanced(&key) {
            return event;
        }
        if let Some(event) = self.special_key(&key) {
            return event;
        }
        if !pointer(&key)
            && let Some(event) = self.board_key(&key).or_else(|| self.focus_key(&key))
        {
            return event;
        }
        if let Some(event) = self.menu_tapped(&key) {
            return event;
        }
        if self.scrolled(&key) || self.selected(&key) {
            return None;
        }
        self.selection = None;
        let moved = match key {
            Key::Right => self.opened(),
            Key::Left => self.closed(),
            _ => None,
        };
        if let Some(line) = moved {
            self.line = line;
            self.menu_index = 0;
            return None;
        }
        match self.completion() {
            Some(found) if matches!(key, Key::Tab | Key::Enter | Key::Up | Key::Down) => {
                self.menu_key(&found, &key)
            }
            _ => self.prompt_key(key),
        }
    }
}

fn pointer(key: &Key) -> bool {
    matches!(
        key,
        Key::Press(..) | Key::Drag(..) | Key::Release(..) | Key::WheelUp(..) | Key::WheelDown(..)
    )
}
