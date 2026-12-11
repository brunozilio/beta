use super::scanner::scanner;
use super::{CURSOR_MARK, Event, INPUT_ROWS, MENU_ROWS, Terminal};
use crate::editor::Line;
use crate::editor::MenuEntry;
use crate::keys::Key;
use crate::mention;
use crate::mention::Known;
use crate::theme;
use crate::theme::{POINTER, SHELL};
use crate::theme::{Theme, Tone};
use std::io::Write;
use sys::tr;

const GHOST_MARGIN: usize = 7;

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
            self.inline_ghost(columns)
        };
        let shell = self.shell();
        let (line, tone) = match &shell {
            Some(command) => (command, Tone::Shell),
            None => (&self.line, Tone::Dim),
        };
        let (mut framed, at) =
            composer(&self.theme, line, &self.known, &placeholder, columns, tone);
        if let Some(top) = framed.first_mut() {
            *top = self.titled(top);
        }
        (framed, at)
    }

    pub(super) fn shell(&self) -> Option<Line> {
        self.viewed()
            .is_none()
            .then(|| shell_command(&self.line))
            .flatten()
    }

    pub(super) fn ghost(&self) -> Option<String> {
        let typed = self.line.text.as_str();
        if typed.is_empty() {
            return (!self.suggestion.is_empty()).then(|| self.suggestion.clone());
        }
        let at_end = self.line.cursor == typed.len() && !typed.contains('\n');
        self.shell().filter(|_| at_end)?;
        let offered = Some(self.suggestion.as_str())
            .filter(|offered| offered.len() > typed.len() && offered.starts_with(typed));
        let found = offered.or_else(|| self.history.completing(typed))?;
        found.get(typed.len()..).map(str::to_string)
    }

    pub(super) fn take_ghost(&mut self) {
        let Some(rest) = self.ghost() else {
            return;
        };
        self.line = Line::of(&format!("{}{rest}", self.line.text));
        if self.line.text == self.suggestion {
            self.suggestion.clear();
        }
    }

    fn inline_ghost(&self, columns: usize) -> String {
        let (Some(rest), Some(command)) = (self.ghost(), self.shell()) else {
            return String::new();
        };
        let room = columns
            .saturating_sub(GHOST_MARGIN)
            .saturating_sub(theme::width(&command.text));
        if room <= 1 {
            return String::new();
        }
        self.theme.dim(&theme::clip(&rest, room))
    }

    pub(super) fn edge(&self) -> Tone {
        if self.shell().is_some() {
            Tone::Shell
        } else {
            Tone::Dim
        }
    }

    pub(super) fn footer(&self) -> String {
        if let Some(hint) = self.select_hint() {
            return hint;
        }
        let pill = self.pill_shown();
        let mode = match self.modes.get(self.mode) {
            _ if self.shell().is_some() => Some(format!(
                "{} {}",
                self.theme.shell(tr!("Shell")),
                self.theme.dim(tr!("(tab turns words into a command)"))
            )),
            Some((name, footer)) if self.mode > 0 => Some(format!(
                "{} {}",
                self.theme.mode(name, sys::words::tr(footer)),
                self.theme.dim(tr!("(shift+tab to cycle)"))
            )),
            _ => None,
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
        let window = theme::window_around(entries.len(), self.menu_index, MENU_ROWS);
        let widest = window
            .clone()
            .map(|row| theme::width(&entries[row].name))
            .max()
            .unwrap_or(0);
        let column = widest.clamp(23, (self.columns() / 2).max(23));
        let room = self.columns().saturating_sub(column + 7).max(10);
        window
            .map(|row| {
                let entry = &entries[row];
                let name = theme::pad(&entry.name, column);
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

pub(crate) fn shell_command(line: &Line) -> Option<Line> {
    let text = line.text.strip_prefix(SHELL)?;
    Some(Line {
        text: text.to_string(),
        cursor: line.cursor.saturating_sub(SHELL.len()),
    })
}

pub(crate) fn composer(
    theme: &Theme,
    line: &Line,
    known: &Known,
    placeholder: &str,
    columns: usize,
    tone: Tone,
) -> (Vec<String>, Option<(usize, usize)>) {
    let (rows, at) = editor_rows(line, known, columns.saturating_sub(6));
    let pointer = match tone {
        Tone::Shell => theme.shell(&theme.bold(SHELL)),
        Tone::Dim | Tone::Accent => theme.accent(&theme.bold(POINTER)),
    };
    let lines: Vec<String> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let marker = if index == 0 {
                pointer.clone()
            } else {
                " ".to_string()
            };
            format!("{marker} {}{placeholder}", mention::paint(theme, row))
        })
        .collect();
    let framed = theme::frame(theme, &lines, columns, tone);
    (framed, at.map(|(row, column)| (row + 1, column + 4)))
}

fn editor_rows(
    line: &Line,
    known: &Known,
    columns: usize,
) -> (Vec<String>, Option<(usize, usize)>) {
    let shown = known.shown_at(&line.text, Some((line.cursor, CURSOR_MARK)));
    let rows = mention::spaced(shown.split('\n').flat_map(|row| theme::wrap(row, columns)));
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
    use super::editor_rows;
    use crate::editor::Line;
    use crate::mention::Known;
    use crate::terminal::INPUT_ROWS;

    #[test]
    fn editor_rows_report_where_the_cursor_is() {
        let line = Line {
            text: "abc".to_string(),
            cursor: 1,
        };
        assert_eq!(
            editor_rows(&line, &Known::default(), 20),
            (vec!["abc".to_string()], Some((0, 1)))
        );
        let second = Line::of("ab\ncd");
        assert_eq!(editor_rows(&second, &Known::default(), 20).1, Some((1, 2)));
    }

    #[test]
    fn input_box_keeps_only_the_last_rows() {
        let text = "x\n".repeat(20);
        let line = Line::of(&text);
        let (rows, at) = editor_rows(&line, &Known::default(), 20);
        assert_eq!(rows.len(), INPUT_ROWS);
        assert_eq!(at, Some((INPUT_ROWS - 1, 0)));
    }

    #[test]
    fn a_mention_shows_as_a_chip_and_the_cursor_counts_its_width() {
        let known = Known {
            agents: vec![crate::editor::MenuEntry {
                name: "explore".to_string(),
                description: String::new(),
            }],
            ..Known::default()
        };
        let (rows, at) = editor_rows(&Line::of("@explore hi"), &known, 40);
        let raw = "\u{a0}agent\u{a0}\u{a0}explore\u{a0} hi".to_string();
        assert_eq!(rows, vec![raw]);
        assert_eq!(at, Some((0, 19)));
        let (beside, at) = editor_rows(&Line::of("@explore"), &known, 40);
        assert_eq!(
            beside,
            vec!["\u{a0}agent\u{a0}\u{a0}explore\u{a0}".to_string()]
        );
        assert_eq!(at, Some((0, 16)));
        let inside = Line {
            text: "@explore".to_string(),
            cursor: 4,
        };
        assert_eq!(
            editor_rows(&inside, &known, 40),
            (vec!["@explore".to_string()], Some((0, 4)))
        );
    }

    #[test]
    fn rows_of_chips_get_a_blank_row_between_them_and_the_cursor_follows() {
        let known = Known {
            agents: vec![crate::editor::MenuEntry {
                name: "explore".to_string(),
                description: String::new(),
            }],
            ..Known::default()
        };
        let (rows, at) = editor_rows(&Line::of("@explore @explore hi"), &known, 20);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1], "");
        assert_eq!(at, Some((2, 19)));
    }
}
