use super::{CLICK_SLACK, GUTTER, Point, Terminal};
use crate::clipboard;
use crate::keys::Key;
use crate::theme;
use std::io::Write;
use std::time::Instant;
use words::tr;

pub(super) fn ordered((a, b): (Point, Point)) -> (Point, Point) {
    if a <= b { (a, b) } else { (b, a) }
}

fn selected_text(lines: &[String], from: Point, to: Point) -> String {
    let rows: Vec<String> = (from.0..=to.0.min(lines.len().saturating_sub(1)))
        .map(|row| {
            let start = if row == from.0 { from.1 } else { 0 };
            let end = if row == to.0 { to.1 + 1 } else { usize::MAX };
            let plain = theme::strip(&lines[row]);
            let cut = columns_of(&plain, start, end);
            cut.trim_end().to_string()
        })
        .collect();
    rows.join("\n").trim_matches('\n').to_string()
}

fn columns_of(plain: &str, start: usize, end: usize) -> String {
    let mut at = 0;
    let mut cut = String::new();
    for c in plain.chars() {
        let wide = theme::cell_width(c);
        if at + wide.max(1) > start && at < end {
            cut.push(c);
        }
        at += wide;
    }
    cut
}

impl<W: Write> Terminal<W> {
    pub(super) fn tapped_row(&self, key: &Key) -> Option<usize> {
        let Key::Release(row, column) = *key else {
            return None;
        };
        let (anchor, _) = self.selection?;
        let at = column.saturating_sub(GUTTER);
        (anchor.0 == row && anchor.1.abs_diff(at) <= CLICK_SLACK).then_some(row)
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
                let hit = |term: &mut Self| {
                    term.board_clicked(*row) || term.hint_clicked(*row) || term.expand_clicked(*row)
                };
                if click && self.dialog.is_none() && hit(self) {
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
        self.copy(&text);
    }

    pub fn copy(&mut self, text: &str) {
        let copied = (self.copy)(text);
        if !copied && self.osc52 {
            self.outbox.push_str(&clipboard::osc52(text));
        }
        let copied = match text.chars().count() {
            _ if !copied && !self.osc52 => {
                tr!("Couldn't copy: install wl-clipboard or xclip").to_string()
            }
            1 => tr!("Copied 1 character").to_string(),
            count => tr!("Copied {} characters", count),
        };
        self.flash = Some((copied, Instant::now()));
    }
}
