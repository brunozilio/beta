use super::text::{pad, width};
use super::wrap::wrap;
use super::{POINTER, Theme, Tone};
use crate::mention::{Known, chips, paint};

pub fn echo(theme: &Theme, text: &str, columns: usize) -> String {
    echo_with(theme, text, &Known::default(), columns)
}

pub fn echo_with(theme: &Theme, text: &str, known: &Known, columns: usize) -> String {
    let marker = theme.accent(&theme.bold(POINTER));
    let found = known.found(text);
    let mut rows: Vec<String> = text
        .split('\n')
        .flat_map(|row| wrap(row, columns))
        .enumerate()
        .map(|(index, row)| match index {
            0 => format!("{marker} {}", paint(theme, &row, known)),
            _ => format!("  {}", paint(theme, &row, known)),
        })
        .collect();
    if !found.is_empty() {
        rows.push(String::new());
        rows.extend(
            chips(theme, &found, columns)
                .iter()
                .map(|row| format!("  {row}")),
        );
    }
    rows.iter()
        .map(|row| theme.band(row, columns + 2))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn box_text(theme: &Theme, lines: &[&str]) -> String {
    let inner = lines.iter().map(|line| width(line)).max().unwrap_or(0);
    let edge = theme.accent("│");
    let mut out = vec![theme.accent(&format!("╭{}╮", "─".repeat(inner + 2)))];
    for line in lines {
        let fill = " ".repeat(inner - width(line));
        out.push(format!("{edge} {line}{fill} {edge}"));
    }
    out.push(theme.accent(&format!("╰{}╯", "─".repeat(inner + 2))));
    out.join("\n")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodoStatus {
    Pending,
    InProgress,
    Completed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoLine {
    pub content: String,
    pub status: TodoStatus,
}

pub fn todo_lines(theme: &Theme, todos: &[TodoLine]) -> Vec<String> {
    if todos.is_empty() {
        return vec![theme.dim(sys::tr!("(no tasks)"))];
    }
    todos
        .iter()
        .map(|todo| match todo.status {
            TodoStatus::Completed => theme.dim(&format!("☒ {}", todo.content)),
            TodoStatus::InProgress => theme.bold(&format!("◐ {}", todo.content)),
            TodoStatus::Pending => format!("☐ {}", todo.content),
        })
        .collect()
}

pub fn frame(theme: &Theme, lines: &[String], columns: usize, tone: Tone) -> Vec<String> {
    let inner = columns.saturating_sub(4).max(1);
    let edge = theme.tone(tone, "│");
    let mut out = vec![theme.tone(tone, &format!("╭{}╮", "─".repeat(inner + 2)))];
    out.extend(
        lines
            .iter()
            .map(|line| format!("{edge} {} {edge}", pad(line, inner))),
    );
    out.push(theme.tone(tone, &format!("╰{}╯", "─".repeat(inner + 2))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Level;

    fn plain() -> Theme {
        Theme::new(Level::Plain)
    }

    #[test]
    fn echo_marks_the_first_row_and_indents_the_rest() {
        assert_eq!(echo(&plain(), "a\nb", 10), "❯ a\n  b");
    }

    #[test]
    fn box_pads_every_row_to_the_widest_line() {
        assert_eq!(
            box_text(&plain(), &["ab", "c"]),
            "╭────╮\n│ ab │\n│ c  │\n╰────╯"
        );
    }

    #[test]
    fn todo_lines_mark_each_status() {
        assert_eq!(todo_lines(&plain(), &[]), vec!["(no tasks)"]);
        let todos = [
            TodoLine {
                content: "a".to_string(),
                status: TodoStatus::Pending,
            },
            TodoLine {
                content: "b".to_string(),
                status: TodoStatus::InProgress,
            },
            TodoLine {
                content: "c".to_string(),
                status: TodoStatus::Completed,
            },
        ];
        assert_eq!(todo_lines(&plain(), &todos), vec!["☐ a", "◐ b", "☒ c"]);
    }

    #[test]
    fn frame_draws_a_box_of_the_given_width() {
        let lines = frame(&plain(), &["hi".to_string()], 10, Tone::Dim);
        assert_eq!(lines, vec!["╭────────╮", "│ hi     │", "╰────────╯"]);
    }

    #[test]
    fn echo_lists_the_mentions_as_chips_under_the_message() {
        let known = Known {
            skills: vec![crate::editor::MenuEntry {
                name: "better-layout".to_string(),
                description: String::new(),
            }],
            ..Known::default()
        };
        assert_eq!(
            echo_with(&plain(), "use @better-layout", &known, 40),
            "❯ use @better-layout\n\n   skill  better-layout"
        );
        assert_eq!(
            echo_with(&plain(), "hi @nobody", &known, 40),
            "❯ hi @nobody"
        );
    }
}
