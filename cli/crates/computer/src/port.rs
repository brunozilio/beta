use crate::keys::{Chord, Modifier};
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) fn let_through(act: Pointer, problem: String) -> Result<(), String> {
    match act {
        Pointer::Release(_) => Ok(()),
        _ => Err(problem),
    }
}

pub(crate) fn halted(cancel: &AtomicBool) -> Result<(), String> {
    match cancel.load(Ordering::SeqCst) {
        true => Err("cancelled".to_string()),
        false => Ok(()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Frame {
    pub fn holds(&self, (x, y): (i32, i32)) -> bool {
        let inside = |at: i32, from: i32, size: u32| {
            let from = i64::from(from);
            (from..from + i64::from(size)).contains(&i64::from(at))
        };
        inside(x, self.x, self.width) && inside(y, self.y, self.height)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    pub name: String,
    pub frame: Frame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub owner: Option<u64>,
    pub id: u64,
    pub pid: u32,
    pub app: String,
    pub title: String,
    pub frame: Frame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    Move,
    Press(u8),
    Release(u8),
    Scroll(i32, i32),
}

#[derive(Debug, Clone, Copy)]
pub struct Target<'a> {
    pub window: &'a Window,
    pub foreground: bool,
}

pub trait Desktop: Send {
    fn displays(&mut self) -> Result<Vec<Display>, String>;

    fn apps(&mut self) -> Result<Vec<App>, String>;

    fn windows(&mut self) -> Result<Vec<Window>, String>;

    fn capture(&mut self, window: &Window) -> Result<Picture, String>;

    fn native(&mut self, window: &Window) -> Result<Picture, String> {
        self.capture(window)
    }

    fn pointer(
        &mut self,
        target: Target,
        at: (i32, i32),
        act: Pointer,
        held: &[Modifier],
    ) -> Result<(), String>;

    fn key(&mut self, target: Target, chord: &Chord, down: bool) -> Result<(), String>;

    fn text(&mut self, target: Target, text: &str, cancel: &AtomicBool) -> Result<(), String>;

    fn launch(&mut self, app: &App) -> Result<(), String>;

    fn clipboard(&mut self) -> Result<String, String>;

    fn set_clipboard(&mut self, text: &str) -> Result<(), String>;
}
