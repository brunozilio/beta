use super::text::{pad, width};
use super::wrap::wrap;
use super::{POINTER, SHELL, Theme, Tone};
use crate::mention::{Known, paint};

pub fn echo(theme: &Theme, text: &str, columns: usize) -> String {
    echo_with(theme, text, &Known::default(), columns)
}

pub fn echo_with(theme: &Theme, text: &str, known: &Known, columns: usize) -> String {
    match text.strip_prefix(SHELL) {
        Some(command) => echoed(theme, command, columns, |row| theme.shell(row), SHELL),
        None => echoed(
            theme,
            &known.shown(text),
            columns,
            |row| paint(theme, row),
            POINTER,
        ),
    }
}

fn echoed(
    theme: &Theme,
    text: &str,
    columns: usize,
    painted: impl Fn(&str) -> String,
    pointer: &str,
) -> String {
    let marker = match pointer {
        SHELL => theme.shell(&theme.bold(SHELL)),
        _ => theme.accent(&theme.bold(POINTER)),
    };
    text.split('\n')
        .flat_map(|row| wrap(row, columns))
        .enumerate()
        .map(|(index, row)| match index {
            0 => format!("{marker} {}", painted(&row)),
            _ => format!("  {}", painted(&row)),
        })
        .map(|row| match pointer {
            SHELL => theme.shell_band(&row, columns + 2),
            _ => theme.band(&row, columns + 2),
        })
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
    fn a_shell_line_echoes_with_the_shell_mark_in_the_shell_colour() {
        assert_eq!(echo(&plain(), "!ls -la", 20), "! ls -la");
        let coloured = echo(&Theme::new(Level::TrueColor), "!ls", 20);
        assert!(coloured.contains("\x1b[38;2;253;93;177mls"), "{coloured:?}");
        assert!(!coloured.contains(POINTER));
    }

    #[test]
    fn a_shell_line_sits_on_a_pink_band_and_a_message_on_the_grey_one() {
        let dark = Theme::new(Level::TrueColor).with_shade(crate::theme::Shade::Dark);
        let shell = echo(&dark, "!ls", 20);
        assert!(shell.contains("48;2;72;30;54"), "{shell:?}");
        assert!(!shell.contains("48;2;55;55;55"), "{shell:?}");
        let message = echo(&dark, "ls", 20);
        assert!(message.contains("48;2;55;55;55"), "{message:?}");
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
    fn echo_shows_each_known_mention_as_a_chip_in_place() {
        let known = Known {
            agents: vec![crate::editor::MenuEntry {
                name: "explore".to_string(),
                description: String::new(),
            }],
            ..Known::default()
        };
        assert_eq!(
            echo_with(&plain(), "use @explore now", &known, 40),
            format!(
                "❯ use  {:<1$}  explore  now",
                "agent",
                crate::mention::label_width()
            )
        );
        assert_eq!(
            echo_with(&plain(), "hi @nobody", &known, 40),
            "❯ hi @nobody"
        );
    }
}
