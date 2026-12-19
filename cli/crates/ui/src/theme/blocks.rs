use super::text::{pad, width};
use super::wrap::wrap;
use super::{POINTER, SHELL, Theme, Tone};
use crate::mention::{Known, paint, spaced};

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
    spaced(text.split('\n').flat_map(|row| wrap(row, columns)))
        .into_iter()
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
        return vec![theme.dim(words::tr!("(no tasks)"))];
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
mod tests;
