use super::scanner::scanner;
use super::{CURSOR_MARK, Event, INPUT_ROWS, MENU_ROWS, Terminal};
use crate::editor::Line;
use crate::editor::MenuEntry;
use crate::keys::Key;
use crate::mention;
use crate::mention::Known;
use crate::theme;
use crate::theme::POINTER;
use crate::theme::{Theme, Tone};
use std::io::Write;
use sys::tr;

impl<W: Write> Terminal<W> {
    pub(super) fn input_box(&self) -> Vec<String> {
        self.input().0
    }

    pub(super) fn input(&self) -> (Vec<String>, Option<(usize, usize)>) {
        let columns = self.columns().saturating_sub(1);
        let empty = self.line.text.is_empty();
        let placeholder = if let Some(text) = self.placeholder().filter(|_| empty) {
            self.theme.dim(&format!(" {text}"))
        } else if empty && self.turn.is_some() {
            let hint = theme::clip(
                tr!(
                    "type to queue for the next turn · ↑ edits the last queued · /btw asks on the side"
                ),
                columns.saturating_sub(9),
            );
            self.theme.dim(&format!(" {hint}"))
        } else if empty && !self.suggestion.is_empty() {
            let ghost = format!("{}  {}", self.suggestion, tr!("tab to use"));
            self.theme.dim(&format!(
                " {}",
                theme::clip(&ghost, columns.saturating_sub(9))
            ))
        } else {
            String::new()
        };
        let (mut framed, at) =
            composer(&self.theme, &self.line, &self.known, &placeholder, columns);
        if let Some(top) = framed.first_mut() {
            *top = self.titled(top);
        }
        (framed, at)
    }

    pub(super) fn footer(&self) -> String {
        let named = self
            .modes
            .get(self.mode)
            .map_or(idle_footer(), |footer| sys::words::tr(footer));
        if let Some(hint) = self.select_hint() {
            return hint;
        }
        let pill = self.pill_shown();
        let quiet = self.spoke || pill.is_some();
        let mode = match (self.mode, self.turn.is_some(), quiet) {
            (0, true, _) | (0, false, true) => None,
            (0, false, false) => Some(self.theme.dim(named)),
            _ => Some(self.theme.accent(named)),
        };
        let busy = self.turn.as_ref().map(|turn| {
            let scan = scanner(&self.theme, turn.started.elapsed(), self.motion);
            format!("{scan}  esc {}", self.theme.dim(tr!("interrupt")))
        });
        let parts: Vec<String> = busy.into_iter().chain(mode).chain(pill).collect();
        let left = format!("  {}", parts.join(&self.theme.dim(" · ")));
        let right = self.theme.dim(&format!("{}  ", self.hint));
        theme::spread(&left, &right, self.columns().saturating_sub(1))
    }

    pub(super) fn menu_block(&self) -> Vec<String> {
        let Some(found) = self.completion() else {
            return Vec::new();
        };
        let rule = "─".repeat(self.columns().saturating_sub(1));
        let mut lines = vec![self.theme.dim(&rule)];
        lines.extend(self.menu_lines(&found.entries));
        lines
    }

    pub(super) fn menu_tapped(&mut self, key: &Key) -> Option<Option<Event>> {
        let row = self.tapped_row(key)?;
        let found = self.completion()?;
        let end = self
            .screen
            .rows()
            .saturating_sub(self.input_box().len() + self.under_input());
        let window = theme::window_around(found.entries.len(), self.menu_index, MENU_ROWS);
        let first = end.checked_sub(window.len())?;
        let at = row.checked_sub(first).filter(|at| *at < window.len())?;
        self.selection = None;
        self.menu_index = window.start + at;
        Some(self.menu_key(&found, &Key::Enter))
    }

    pub(super) fn menu_lines(&self, entries: &[MenuEntry]) -> Vec<String> {
        let room = self.columns().saturating_sub(30).max(10);
        theme::window_around(entries.len(), self.menu_index, MENU_ROWS)
            .map(|row| {
                let entry = &entries[row];
                let name = format!("{:<23}", entry.name);
                let about = theme::clip(&entry.description, room);
                if row == self.menu_index {
                    let text = format!("{POINTER} {name} {about}");
                    self.theme.accent(&self.theme.bold(&text))
                } else {
                    let name = mention::paint(&self.theme, &name, &self.known);
                    format!("  {name} {}", self.theme.dim(&about))
                }
            })
            .collect()
    }
}

pub(crate) fn composer(
    theme: &Theme,
    line: &Line,
    known: &Known,
    placeholder: &str,
    columns: usize,
) -> (Vec<String>, Option<(usize, usize)>) {
    let (rows, at) = editor_rows(line, columns.saturating_sub(6));
    let lines: Vec<String> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let marker = if index == 0 {
                theme.accent(&theme.bold(POINTER))
            } else {
                " ".to_string()
            };
            format!(
                "{marker} {}{placeholder}",
                mention::paint(theme, row, known)
            )
        })
        .collect();
    let framed = theme::frame(theme, &lines, columns, Tone::Dim);
    (framed, at.map(|(row, column)| (row + 1, column + 4)))
}

fn editor_rows(line: &Line, columns: usize) -> (Vec<String>, Option<(usize, usize)>) {
    let mut marked = String::with_capacity(line.text.len() + CURSOR_MARK.len_utf8());
    marked.push_str(&line.text[..line.cursor]);
    marked.push(CURSOR_MARK);
    marked.push_str(&line.text[line.cursor..]);
    let rows: Vec<String> = marked
        .split('\n')
        .flat_map(|row| theme::wrap(row, columns))
        .collect();
    let start = rows.len().saturating_sub(INPUT_ROWS);
    let at = rows.iter().enumerate().find_map(|(index, row)| {
        let before = &row[..row.find(CURSOR_MARK)?];
        Some((index.checked_sub(start)?, before.chars().count()))
    });
    let shown = rows
        .iter()
        .skip(start)
        .map(|row| row.replace(CURSOR_MARK, ""))
        .collect();
    (shown, at)
}

fn idle_footer() -> &'static str {
    tr!("/ for commands · @ for files · ! for shell · shift+tab for modes")
}

#[cfg(test)]
mod tests {
    use super::editor_rows;
    use crate::editor::Line;
    use crate::terminal::INPUT_ROWS;

    #[test]
    fn editor_rows_report_where_the_cursor_is() {
        let line = Line {
            text: "abc".to_string(),
            cursor: 1,
        };
        assert_eq!(
            editor_rows(&line, 20),
            (vec!["abc".to_string()], Some((0, 1)))
        );
        let second = Line::of("ab\ncd");
        assert_eq!(editor_rows(&second, 20).1, Some((1, 2)));
    }

    #[test]
    fn input_box_keeps_only_the_last_rows() {
        let text = "x\n".repeat(20);
        let line = Line::of(&text);
        let (rows, at) = editor_rows(&line, 20);
        assert_eq!(rows.len(), INPUT_ROWS);
        assert_eq!(at, Some((INPUT_ROWS - 1, 0)));
    }
}
