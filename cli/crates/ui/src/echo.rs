use crate::keys::{Key, KeyParser};
use crate::safe;
use crate::screen::{SYNC_OFF, SYNC_ON};
use crate::theme::width;
use std::collections::VecDeque;

const OPEN: &str = "\x1b]5379;";
const CLOSE: &str = "\x1b\\";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub row: usize,
    pub column: usize,
    pub room: usize,
    pub left: usize,
}

pub fn mark(taken: u64, spot: Option<Spot>) -> String {
    let place = spot.map_or(String::new(), |spot| {
        let Spot {
            row,
            column,
            room,
            left,
        } = spot;
        format!(";{row};{column};{room};{left}")
    });
    format!("{OPEN}{taken}{place}{CLOSE}")
}

fn marked(data: &str) -> Option<(&str, u64, Option<Spot>)> {
    let (body, mark) = data.strip_suffix(CLOSE)?.rsplit_once(OPEN)?;
    let numbers: Vec<usize> = mark
        .split(';')
        .map(|each| each.parse().ok())
        .collect::<Option<_>>()?;
    let (taken, spot) = match numbers.as_slice() {
        [taken] => (*taken, None),
        [taken, row, column, room, left] => (
            *taken,
            Some(Spot {
                row: *row,
                column: *column,
                room: *room,
                left: *left,
            }),
        ),
        _ => return None,
    };
    Some((body, taken as u64, spot))
}

enum Step {
    Put(String),
    Erase,
    Other,
}

fn step(key: Key) -> Step {
    let drawn = |text: &str| {
        text.chars()
            .all(|c| safe::glyph(c) == c && width(c.encode_utf8(&mut [0; 4])) > 0)
    };
    match key {
        Key::Text(text) if drawn(&text) => Step::Put(text),
        Key::Backspace => Step::Erase,
        _ => Step::Other,
    }
}

#[derive(Default)]
pub struct Echo {
    parser: KeyParser,
    sent: u64,
    waiting: VecDeque<(u64, Step)>,
    spot: Option<Spot>,
}

impl Echo {
    pub fn typed(&mut self, data: &str) -> String {
        for key in self.parser.feed_whole(data.as_bytes()) {
            self.sent += 1;
            self.waiting.push_back((self.sent, step(key)));
        }
        self.drawn()
    }

    pub fn shown(&mut self, data: &str) -> String {
        let Some((body, taken, spot)) = marked(data) else {
            return data.to_string();
        };
        self.waiting.retain(|(at, _)| *at > taken);
        self.spot = spot;
        let ahead = self.drawn();
        match body.strip_suffix(SYNC_OFF) {
            Some(open) if !ahead.is_empty() => {
                let ahead = ahead.strip_prefix(SYNC_ON).unwrap_or(&ahead);
                format!("{open}{ahead}")
            }
            _ => format!("{body}{ahead}"),
        }
    }

    fn drawn(&self) -> String {
        let Some(spot) = self.spot else {
            return String::new();
        };
        let mut text = String::new();
        let mut erased = 0;
        let mut steps = 0;
        for (_, step) in &self.waiting {
            match step {
                Step::Put(more) if starts_a_command(&text, more, spot.left - erased) => break,
                Step::Put(more) if width(&text) + width(more) < spot.room + erased => {
                    text.push_str(more);
                }
                Step::Erase if text.pop().is_some() => {}
                Step::Erase if erased < spot.left => erased += 1,
                _ => break,
            }
            steps += 1;
        }
        if steps == 0 {
            return String::new();
        }
        let row = spot.row + 1;
        let start = spot.column.saturating_sub(erased) + 1;
        let end = start + width(&text);
        let blank = " ".repeat((spot.room + erased).saturating_sub(width(&text)));
        format!(
            "{SYNC_ON}\x1b[{row};{start}H\x1b[0m{text}{blank}\x1b[{row};{end}H\x1b[?25h{SYNC_OFF}"
        )
    }
}

fn starts_a_command(text: &str, more: &str, left: usize) -> bool {
    text.is_empty() && left == 0 && more.starts_with(crate::theme::SHELL)
}

#[cfg(test)]
mod tests;
