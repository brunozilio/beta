use super::{
    BUSY_FOOTER, CURSOR_MARK, Event, IDLE_FOOTER, INPUT_HINT, INPUT_ROWS, MENU_ROWS,
    SUGGESTION_KEY, Terminal,
};
use crate::editor::Line;
use crate::editor::MenuEntry;
use crate::keys::Key;
use crate::theme;
use crate::theme::POINTER;
use crate::theme::Theme;
use crate::theme::Tone;
use std::io::Write;

impl<W: Write> Terminal<W> {
    pub(super) fn input_box(&self) -> Vec<String> {
        self.input().0
    }

    pub(super) fn input(&self) -> (Vec<String>, Option<(usize, usize)>) {
        let columns = self.columns().saturating_sub(1);
        let (rows, at) = editor_rows(&self.line, columns.saturating_sub(6));
        let empty = self.line.text.is_empty();
        let placeholder = if empty && self.turn.is_some() {
            let hint = theme::clip(INPUT_HINT, columns.saturating_sub(9));
            self.theme.dim(&format!(" {hint}"))
        } else if empty && !self.suggestion.is_empty() {
            let ghost = format!("{}  {SUGGESTION_KEY}", self.suggestion);
            self.theme.dim(&format!(
                " {}",
                theme::clip(&ghost, columns.saturating_sub(9))
            ))
        } else {
            String::new()
        };
        let lines: Vec<String> = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let marker = if index == 0 {
                    self.theme.accent(&self.theme.bold(POINTER))
                } else {
                    " ".to_string()
                };
                format!("{marker} {row}{placeholder}")
            })
            .collect();
        let framed = theme::frame(&self.theme, &lines, columns, Tone::Dim);
        (framed, at.map(|(row, column)| (row + 1, column + 4)))
    }

    pub(super) fn footer(&self) -> String {
        let named = self
            .modes
            .get(self.mode)
            .map_or(IDLE_FOOTER, String::as_str);
        let left = match (self.mode, self.turn.is_some()) {
            (0, true) => self.theme.dim(&format!("  {BUSY_FOOTER}")),
            (0, false) => self.theme.dim(&format!("  {named}")),
            _ => format!("  {}", self.theme.accent(named)),
        };
        let left = match self.pill() {
            Some(pill) => format!("{left}{}", self.theme.dim(&format!(" · {pill}"))),
            None => left,
        };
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
            .saturating_sub(self.input_box().len() + 1);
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
                    format!("  {name} {}", self.theme.dim(&about))
                }
            })
            .collect()
    }
}

pub(super) fn echo_text(theme: &Theme, text: &str, columns: usize) -> String {
    let marker = theme.accent(&theme.bold(POINTER));
    text.split('\n')
        .flat_map(|row| theme::wrap(row, columns))
        .enumerate()
        .map(|(index, row)| match index {
            0 => format!("{marker} {row}"),
            _ => format!("  {row}"),
        })
        .map(|row| theme.band(&row, columns + 2))
        .collect::<Vec<_>>()
        .join("\n")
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

#[cfg(test)]
mod tests {
    use super::{echo_text, editor_rows};
    use crate::editor::Line;
    use crate::terminal::INPUT_ROWS;
    use crate::theme::{Level, Theme};

    #[test]
    fn echo_marks_the_first_row_and_indents_the_rest() {
        let theme = Theme::new(Level::Plain);
        assert_eq!(echo_text(&theme, "a\nb", 10), "❯ a\n  b");
    }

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
