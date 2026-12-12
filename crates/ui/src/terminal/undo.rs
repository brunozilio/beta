use crate::editor::Line;
use crate::keys::Key;

const DEPTH: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Run {
    Typing,
    Erasing,
}

#[derive(Debug, Default)]
pub(super) struct Undo {
    done: Vec<Line>,
    undone: Vec<Line>,
    run: Option<Run>,
}

fn new_word(before: &Line, key: &Key) -> bool {
    let spaced = |c: char| c.is_whitespace();
    match key {
        Key::Text(text) => {
            before.text[..before.cursor].ends_with(spaced) && !text.starts_with(spaced)
        }
        _ => false,
    }
}

fn run_of(key: &Key) -> Option<Run> {
    match key {
        Key::Text(text) if text.chars().count() == 1 => Some(Run::Typing),
        Key::Backspace | Key::Delete => Some(Run::Erasing),
        _ => None,
    }
}

impl Undo {
    pub(super) fn changed(&mut self, before: Line, key: &Key) {
        let run = run_of(key);
        let joined =
            run.is_some() && run == self.run && !self.done.is_empty() && !new_word(&before, key);
        if !joined {
            self.keep(before);
        }
        self.run = run;
        self.undone.clear();
    }

    pub(super) fn replaced(&mut self, before: Line) {
        self.keep(before);
        self.run = None;
        self.undone.clear();
    }

    pub(super) fn pause(&mut self) {
        self.run = None;
    }

    pub(super) fn undo(&mut self, now: &Line) -> Option<Line> {
        let line = self.done.pop()?;
        self.undone.push(now.clone());
        self.run = None;
        Some(line)
    }

    pub(super) fn redo(&mut self, now: &Line) -> Option<Line> {
        let line = self.undone.pop()?;
        self.done.push(now.clone());
        self.run = None;
        Some(line)
    }

    pub(super) fn clear(&mut self) {
        *self = Undo::default();
    }

    fn keep(&mut self, line: Line) {
        if self.done.len() == DEPTH {
            self.done.remove(0);
        }
        self.done.push(line);
    }
}

#[cfg(test)]
mod tests;
