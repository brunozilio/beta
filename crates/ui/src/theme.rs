use std::ops::Range;

use super::keys::escape_len;
use super::syntax::Kind;
use json::Value;

pub const BULLET: &str = "⏺";
pub const BRANCH: &str = "⎿";
pub const BRANCH_INDENT: usize = 5;
const ERROR_MARK: usize = 2;
pub const EXPAND_HINT: &str = "(click or ctrl+o to expand)";
pub const STAR: &str = "✻";
pub const POINTER: &str = "❯";

const ESC: char = '\x1b';
const RESET: &str = "\x1b[0m";
const SELECT_ON: &str = "\x1b[0m\x1b[7m";
const PREVIEW_LINES: usize = 3;
const DIFF_LINES: usize = 16;
const DIFF_HEADER_LINES: usize = 4;
const FIELD_INDENT: &str = "  ";
const FIELD_ROWS: usize = 12;

const TRUE_DARK: [&str; 7] = [
    "38;2;198;120;221",
    "38;2;152;195;121",
    "38;2;209;154;102",
    "38;2;127;132;142;3",
    "38;2;97;175;239",
    "38;2;229;192;123",
    "38;2;86;182;194",
];
const TRUE_LIGHT: [&str; 7] = [
    "38;2;166;38;164",
    "38;2;80;161;79",
    "38;2;152;104;1",
    "38;2;160;161;167;3",
    "38;2;64;120;242",
    "38;2;193;132;1",
    "38;2;1;132;188",
];
const ANSI256_DARK: [&str; 7] = [
    "38;5;176",
    "38;5;114",
    "38;5;173",
    "38;5;245;3",
    "38;5;75",
    "38;5;180",
    "38;5;73",
];
const ANSI256_LIGHT: [&str; 7] = [
    "38;5;127",
    "38;5;28",
    "38;5;94",
    "38;5;246;3",
    "38;5;27",
    "38;5;136",
    "38;5;31",
];
const ANSI16: [&str; 7] = ["35", "32", "33", "90", "34", "33", "36"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Removed,
    Added,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffCodes {
    pub line: &'static str,
    pub emphasis: &'static str,
    pub mark: &'static str,
    pub text: Option<&'static str>,
}

impl DiffCodes {
    fn text_only(code: &'static str) -> DiffCodes {
        let emphasis = if code.is_empty() { "" } else { "1" };
        DiffCodes {
            line: "",
            emphasis,
            mark: code,
            text: Some(code),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Plain,
    Ansi16,
    Ansi256,
    TrueColor,
}

pub fn level(interactive: bool, no_color: bool, term: &str, colorterm: &str) -> Level {
    if !interactive || no_color || term == "dumb" {
        Level::Plain
    } else if colorterm == "truecolor" || colorterm == "24bit" {
        Level::TrueColor
    } else if term.contains("256color") {
        Level::Ansi256
    } else {
        Level::Ansi16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Dim,
    Accent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shade {
    Unknown,
    Light,
    Dark,
}

pub fn shade_from_colorfgbg(value: &str) -> Shade {
    match value
        .rsplit(';')
        .next()
        .and_then(|bg| bg.parse::<u8>().ok())
    {
        Some(7 | 15) => Shade::Light,
        Some(0..=6 | 8) => Shade::Dark,
        _ => Shade::Unknown,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    level: Level,
    shade: Shade,
}

impl Theme {
    pub fn new(level: Level) -> Theme {
        Theme {
            level,
            shade: Shade::Unknown,
        }
    }

    pub fn with_shade(self, shade: Shade) -> Theme {
        Theme { shade, ..self }
    }

    pub fn band(&self, text: &str, columns: usize) -> String {
        let code = match (self.level, self.shade) {
            (Level::TrueColor, Shade::Light) => "48;2;236;236;236",
            (Level::TrueColor, Shade::Dark) => "48;2;55;55;55",
            (Level::Ansi256, Shade::Light) => "48;5;255",
            (Level::Ansi256, Shade::Dark) => "48;5;237",
            _ => return text.to_string(),
        };
        self.sgr(code, "49", &pad(text, columns))
    }

    fn sgr(&self, open: &str, close: &str, text: &str) -> String {
        if self.level == Level::Plain {
            return text.to_string();
        }
        format!("\x1b[{open}m{text}\x1b[{close}m")
    }

    pub fn accent(&self, text: &str) -> String {
        match self.level {
            Level::TrueColor => self.sgr("38;2;215;119;87", "39", text),
            Level::Ansi256 => self.sgr("38;5;173", "39", text),
            Level::Ansi16 | Level::Plain => self.sgr("33", "39", text),
        }
    }

    pub fn dim(&self, text: &str) -> String {
        match self.level {
            Level::TrueColor => self.sgr("38;2;140;140;140", "39", text),
            Level::Ansi256 => self.sgr("38;5;245", "39", text),
            Level::Ansi16 | Level::Plain => self.sgr("2", "22", text),
        }
    }

    pub fn bold(&self, text: &str) -> String {
        self.sgr("1", "22", text)
    }

    pub fn italic(&self, text: &str) -> String {
        self.sgr("3", "23", text)
    }

    pub fn red(&self, text: &str) -> String {
        self.sgr("31", "39", text)
    }

    pub fn green(&self, text: &str) -> String {
        self.sgr("32", "39", text)
    }

    pub fn colored(&self) -> bool {
        self.level != Level::Plain
    }

    pub fn dim_code(&self) -> &'static str {
        match self.level {
            Level::TrueColor => "38;2;140;140;140",
            Level::Ansi256 => "38;5;245",
            Level::Ansi16 => "2",
            Level::Plain => "",
        }
    }

    pub fn syntax_code(&self, kind: Kind) -> &'static str {
        let index = kind as usize;
        let light = self.shade == Shade::Light;
        match (self.level, light) {
            (Level::TrueColor, false) => TRUE_DARK[index],
            (Level::TrueColor, true) => TRUE_LIGHT[index],
            (Level::Ansi256, false) => ANSI256_DARK[index],
            (Level::Ansi256, true) => ANSI256_LIGHT[index],
            (Level::Ansi16, _) => ANSI16[index],
            (Level::Plain, _) => "",
        }
    }

    pub fn diff_codes(&self, side: Side) -> DiffCodes {
        let light = self.shade == Shade::Light;
        let removed = side == Side::Removed;
        let [line, emphasis, mark] = match (self.level, light, removed) {
            (Level::TrueColor, false, true) => {
                ["48;2;74;22;22", "48;2;130;38;38", "38;2;235;110;110"]
            }
            (Level::TrueColor, false, false) => {
                ["48;2;22;58;28", "48;2;38;108;50", "38;2;110;205;125"]
            }
            (Level::TrueColor, true, true) => {
                ["48;2;255;225;225", "48;2;255;175;175", "38;2;190;40;40"]
            }
            (Level::TrueColor, true, false) => {
                ["48;2;220;250;220", "48;2;160;230;160", "38;2;30;130;50"]
            }
            (Level::Ansi256, false, true) => ["48;5;52", "48;5;88", "38;5;203"],
            (Level::Ansi256, false, false) => ["48;5;22", "48;5;28", "38;5;77"],
            (Level::Ansi256, true, true) => ["48;5;224", "48;5;217", "38;5;160"],
            (Level::Ansi256, true, false) => ["48;5;194", "48;5;157", "38;5;28"],
            (Level::Ansi16, _, true) => return DiffCodes::text_only("31"),
            (Level::Ansi16, _, false) => return DiffCodes::text_only("32"),
            (Level::Plain, _, _) => return DiffCodes::text_only(""),
        };
        DiffCodes {
            line,
            emphasis,
            mark,
            text: None,
        }
    }

    pub fn cyan(&self, text: &str) -> String {
        self.sgr("36", "39", text)
    }

    pub fn blue_bright(&self, text: &str) -> String {
        self.sgr("94", "39", text)
    }

    pub fn thought(&self, text: &str) -> String {
        self.italic(&self.dim(text))
    }

    pub fn tone(&self, tone: Tone, text: &str) -> String {
        match tone {
            Tone::Dim => self.dim(text),
            Tone::Accent => self.accent(text),
        }
    }
}

pub fn strip(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == ESC {
            rest = &rest[escape_len(rest)..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

pub fn width(text: &str) -> usize {
    strip(text).chars().count()
}

pub fn clip(text: &str, max: usize) -> String {
    if width(text) <= max {
        return text.to_string();
    }
    let keep = max.saturating_sub(1);
    let mut out = String::new();
    let mut shown = 0;
    let mut rest = text;
    while let Some(c) = rest.chars().next().filter(|_| shown < keep) {
        if c == ESC {
            let len = escape_len(rest);
            out.push_str(&rest[..len]);
            rest = &rest[len..];
        } else {
            out.push(c);
            shown += 1;
            rest = &rest[c.len_utf8()..];
        }
    }
    out.push('…');
    if text.contains(ESC) {
        out.push_str(RESET);
    }
    out
}

pub fn fit(text: &str, columns: usize) -> String {
    if width(text) > columns {
        clip(&strip(text), columns)
    } else {
        text.to_string()
    }
}

pub fn format_tokens(tokens: u64) -> String {
    if tokens < 1000 {
        tokens.to_string()
    } else {
        format!("{:.1}k", tokens as f64 / 1000.0)
    }
}

pub fn plural(count: usize, noun: &str) -> String {
    let suffix = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{suffix}")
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

pub fn meter(theme: &Theme, used: u64, total: u64, cells: usize) -> String {
    let ratio = if total == 0 {
        0.0
    } else {
        used as f64 / total as f64
    };
    let filled = ((ratio * cells as f64).round() as usize).min(cells);
    format!(
        "{}{}",
        theme.accent(&"█".repeat(filled)),
        theme.dim(&"░".repeat(cells - filled))
    )
}

fn arg_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_json(),
    }
}

fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if c.is_whitespace() {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out
}

fn args_text(args: &Value) -> String {
    match args {
        Value::Object(fields) if fields.len() == 1 => arg_text(&fields[0].1),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| format!("{key}: {}", arg_text(value)))
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}

pub fn call_label(theme: &Theme, name: &str, args: &Value, max_chars: usize) -> String {
    let room = max_chars.saturating_sub(name.chars().count() + 2).max(1);
    let text = clip(&collapse_spaces(&args_text(args)), room);
    format!("{}({text})", theme.bold(name))
}

pub fn call_fields(theme: &Theme, name: &str, args: &Value, columns: usize) -> Vec<String> {
    let mut out = vec![theme.bold(name)];
    let Value::Object(fields) = args else {
        return out;
    };
    let room = columns.saturating_sub(FIELD_INDENT.len()).max(1);
    for (key, value) in fields {
        out.push(theme.dim(key));
        out.extend(field_rows(theme, &arg_text(value), room));
    }
    out
}

fn field_rows(theme: &Theme, text: &str, columns: usize) -> Vec<String> {
    let rows: Vec<String> = text
        .trim_end()
        .split('\n')
        .flat_map(|line| wrap(line.trim_end(), columns))
        .collect();
    let hidden = rows.len().saturating_sub(FIELD_ROWS);
    let mut out: Vec<String> = rows
        .iter()
        .take(FIELD_ROWS)
        .map(|row| format!("{FIELD_INDENT}{row}"))
        .collect();
    if hidden > 0 {
        let more = format!("{FIELD_INDENT}… +{}", plural(hidden, "line"));
        out.push(theme.dim(&more));
    }
    out
}

pub fn call_line(theme: &Theme, name: &str, args: &Value, columns: usize) -> String {
    let room = columns.saturating_sub(2);
    let text = args_text(args);
    let fits = name.chars().count() + 2 + text.chars().count() <= room;
    if fits && !text.contains('\n') {
        let label = call_label(theme, name, args, room);
        return format!("{} {label}", theme.green(BULLET));
    }
    let mut lines = call_fields(theme, name, args, room).into_iter();
    let head = format!(
        "{} {}",
        theme.green(BULLET),
        lines.next().unwrap_or_default()
    );
    let rest = lines.map(|line| format!("  {line}"));
    std::iter::once(head)
        .chain(rest)
        .collect::<Vec<_>>()
        .join("\n")
}

fn more(theme: &Theme, hidden: usize) -> Vec<String> {
    if hidden == 0 {
        Vec::new()
    } else {
        let more = format!("… +{} {EXPAND_HINT}", plural(hidden, "line"));
        vec![theme.dim(&more)]
    }
}

fn paint_diff(theme: &Theme, line: &str) -> String {
    if line.starts_with('+') {
        theme.green(line)
    } else if line.starts_with('-') {
        theme.red(line)
    } else {
        theme.dim(line)
    }
}

fn diff_preview(theme: &Theme, text: &str, columns: usize) -> Vec<String> {
    let body: Vec<&str> = text
        .split('\n')
        .skip(DIFF_HEADER_LINES)
        .filter(|line| !line.is_empty() && !line.starts_with("@@") && !line.starts_with('\\'))
        .collect();
    let added = body.iter().filter(|line| line.starts_with('+')).count();
    let removed = body.iter().filter(|line| line.starts_with('-')).count();
    let mut out = vec![format!(
        "Updated with {} and {}",
        plural(added, "addition"),
        plural(removed, "removal")
    )];
    out.extend(
        body.iter()
            .take(DIFF_LINES)
            .map(|line| paint_diff(theme, &clip(line, columns))),
    );
    out.extend(more(theme, body.len().saturating_sub(DIFF_LINES)));
    out
}

pub fn result_preview(theme: &Theme, text: &str, is_error: bool, columns: usize) -> Vec<String> {
    let columns = columns.saturating_sub(BRANCH_INDENT).max(1);
    if !is_error && text.starts_with("Index: ") {
        return diff_preview(theme, text, columns);
    }
    let lines: Vec<&str> = text.trim_end().split('\n').collect();
    let mut out: Vec<String> = lines
        .iter()
        .take(PREVIEW_LINES)
        .enumerate()
        .map(|(index, line)| {
            if is_error && index == 0 {
                let shown = clip(line, columns.saturating_sub(ERROR_MARK));
                theme.red(&format!("✗ {shown}"))
            } else if is_error {
                theme.red(&clip(line, columns))
            } else {
                theme.dim(&clip(line, columns))
            }
        })
        .collect();
    out.extend(more(theme, lines.len().saturating_sub(PREVIEW_LINES)));
    out
}

pub fn result_full(theme: &Theme, text: &str, is_error: bool) -> Vec<String> {
    let diff = !is_error && text.starts_with("Index: ");
    text.trim_end()
        .split('\n')
        .map(|line| match (is_error, diff) {
            (true, _) => theme.red(line),
            (false, true) => paint_diff(theme, line),
            (false, false) => theme.dim(line),
        })
        .collect()
}

pub fn branch(theme: &Theme, lines: &[String]) -> String {
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            if index == 0 {
                format!("  {}  {line}", theme.dim(BRANCH))
            } else {
                format!("     {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn wrap(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(1);
    let chars: Vec<char> = text.chars().collect();
    let mut lines = Vec::new();
    let mut start = 0;
    while chars.len() - start > columns {
        let cut = (1..=columns)
            .rev()
            .find(|&k| chars[start + k] == ' ')
            .unwrap_or(columns);
        lines.push(chars[start..start + cut].iter().collect());
        start += cut;
        if chars.get(start) == Some(&' ') {
            start += 1;
        }
    }
    lines.push(chars[start..].iter().collect());
    lines
}

pub fn highlight(line: &str, from: usize, to: usize) -> String {
    let mut out = String::with_capacity(line.len() + 16);
    let mut seen = String::new();
    let mut on = false;
    let mut shown = 0;
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let len = if c == ESC {
            escape_len(rest)
        } else {
            c.len_utf8()
        };
        let piece = &rest[..len];
        rest = &rest[len..];
        if c == ESC {
            seen.push_str(piece);
            if !on {
                out.push_str(piece);
            }
            continue;
        }
        if shown == from && from < to {
            out.push_str(SELECT_ON);
            on = true;
        }
        out.push_str(piece);
        shown += 1;
        if on && shown == to {
            out.push_str(RESET);
            out.push_str(&seen);
            on = false;
        }
    }
    if on {
        out.push_str(RESET);
    }
    out
}

pub fn hang(text: &str, columns: usize) -> Vec<String> {
    let rows = fold(text, columns);
    if rows.len() < 2 {
        return rows;
    }
    let indent = hang_indent(text).min(columns / 2);
    let pad = " ".repeat(indent);
    let rest = without_lead_space(&rows[1..].concat());
    let mut out = vec![rows[0].clone()];
    out.extend(
        fold(&rest, columns - indent)
            .into_iter()
            .map(|row| format!("{pad}{row}")),
    );
    out
}

fn without_lead_space(text: &str) -> String {
    let mut styles = String::new();
    let mut rest = text;
    while rest.starts_with(ESC) {
        let len = escape_len(rest);
        styles.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    format!("{styles}{}", rest.trim_start_matches(' '))
}

fn hang_indent(text: &str) -> usize {
    let plain = strip(text);
    let body = plain.trim_start_matches(' ');
    let lead = plain.len() - body.len();
    let marked = [BRANCH, BULLET].iter().find(|mark| body.starts_with(*mark));
    match marked {
        Some(mark) => {
            let after = &body[mark.len()..];
            lead + 1 + after.len() - after.trim_start_matches(' ').len()
        }
        None => lead,
    }
}

pub fn fold(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(1);
    if width(text) <= columns {
        return vec![text.to_string()];
    }
    let mut rows = Vec::new();
    let mut styles = String::new();
    let mut row = String::new();
    let mut shown = 0;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let len = if c == ESC {
            escape_len(rest)
        } else {
            c.len_utf8()
        };
        if c == ESC {
            styles.push_str(&rest[..len]);
        } else if shown == columns {
            row.push_str(RESET);
            rows.push(std::mem::replace(&mut row, styles.clone()));
            shown = 0;
        }
        shown += usize::from(c != ESC);
        row.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    rows.push(row);
    rows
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
        return vec![theme.dim("(no tasks)")];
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

pub fn pad(line: &str, columns: usize) -> String {
    format!("{line}{}", " ".repeat(columns.saturating_sub(width(line))))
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

pub fn spread(left: &str, right: &str, columns: usize) -> String {
    let used = width(left) + width(right);
    if columns > used {
        format!("{left}{}{right}", " ".repeat(columns - used))
    } else {
        left.to_string()
    }
}

pub fn window_around(len: usize, selected: usize, size: usize) -> Range<usize> {
    let wanted = selected as isize - (size / 2) as isize;
    let last = len as isize - size as isize;
    let start = wanted.min(last).max(0) as usize;
    start..(start + size).min(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Theme {
        Theme::new(Level::Plain)
    }

    fn text(value: &str) -> Value {
        Value::String(value.to_string())
    }

    #[test]
    fn level_is_plain_without_a_terminal_or_with_no_color() {
        assert_eq!(
            level(false, false, "xterm-256color", "truecolor"),
            Level::Plain
        );
        assert_eq!(
            level(true, true, "xterm-256color", "truecolor"),
            Level::Plain
        );
        assert_eq!(level(true, false, "dumb", ""), Level::Plain);
    }

    #[test]
    fn level_follows_the_terminal_capabilities() {
        assert_eq!(level(true, false, "xterm", "truecolor"), Level::TrueColor);
        assert_eq!(level(true, false, "xterm-256color", ""), Level::Ansi256);
        assert_eq!(level(true, false, "xterm", ""), Level::Ansi16);
    }

    #[test]
    fn plain_theme_adds_no_escape_codes() {
        assert_eq!(plain().accent("x"), "x");
        assert_eq!(plain().thought("x"), "x");
        assert_eq!(plain().red("x"), "x");
    }

    #[test]
    fn true_colour_accent_uses_the_brand_rgb() {
        let theme = Theme::new(Level::TrueColor);
        assert_eq!(theme.accent("x"), "\x1b[38;2;215;119;87mx\x1b[39m");
        assert_eq!(theme.dim("x"), "\x1b[38;2;140;140;140mx\x1b[39m");
        assert_eq!(Theme::new(Level::Ansi16).dim("x"), "\x1b[2mx\x1b[22m");
    }

    #[test]
    fn band_fills_the_row_only_when_the_background_is_known() {
        let theme = Theme::new(Level::Ansi256);
        assert_eq!(theme.band("ab", 4), "ab");
        let light = theme.with_shade(Shade::Light);
        assert_eq!(light.band("ab", 4), "\x1b[48;5;255mab  \x1b[49m");
        let dark = Theme::new(Level::TrueColor).with_shade(Shade::Dark);
        assert!(dark.band("ab", 4).starts_with("\x1b[48;2;55;55;55m"));
        assert_eq!(plain().with_shade(Shade::Dark).band("ab", 4), "ab");
    }

    #[test]
    fn colorfgbg_names_the_background() {
        assert_eq!(shade_from_colorfgbg("0;15"), Shade::Light);
        assert_eq!(shade_from_colorfgbg("15;default;0"), Shade::Dark);
        assert_eq!(shade_from_colorfgbg(""), Shade::Unknown);
    }

    #[test]
    fn strip_and_width_ignore_escape_codes() {
        let styled = "\x1b[1mhi\x1b[22m";
        assert_eq!(strip(styled), "hi");
        assert_eq!(width(styled), 2);
        assert_eq!(width("é⏺"), 2);
    }

    #[test]
    fn clip_marks_the_cut_with_an_ellipsis() {
        assert_eq!(clip("abcdefgh", 5), "abcd…");
        assert_eq!(clip("abc", 5), "abc");
        assert_eq!(clip("abc", 0), "…");
    }

    #[test]
    fn clip_keeps_escape_codes_and_resets_them() {
        assert_eq!(clip("\x1b[2mabcdef\x1b[22m", 3), "\x1b[2mab…\x1b[0m");
    }

    #[test]
    fn fit_strips_styles_only_when_cutting() {
        assert_eq!(fit("\x1b[2mab\x1b[22m", 5), "\x1b[2mab\x1b[22m");
        assert_eq!(fit("\x1b[2mabcdef\x1b[22m", 3), "ab…");
    }

    #[test]
    fn tokens_and_plurals() {
        assert_eq!(format_tokens(999), "999");
        assert_eq!(format_tokens(1500), "1.5k");
        assert_eq!(plural(1, "line"), "1 line");
        assert_eq!(plural(2, "file"), "2 files");
    }

    #[test]
    fn box_pads_every_row_to_the_widest_line() {
        assert_eq!(
            box_text(&plain(), &["ab", "c"]),
            "╭────╮\n│ ab │\n│ c  │\n╰────╯"
        );
    }

    #[test]
    fn meter_fills_by_ratio() {
        assert_eq!(meter(&plain(), 1, 2, 4), "██░░");
        assert_eq!(meter(&plain(), 1, 0, 4), "░░░░");
        assert_eq!(meter(&plain(), 9, 2, 4), "████");
    }

    #[test]
    fn call_label_shows_a_single_argument_bare() {
        let args = Value::Object(vec![("path".to_string(), text("a.txt"))]);
        assert_eq!(
            call_label(&plain(), "read_file", &args, 80),
            "read_file(a.txt)"
        );
    }

    #[test]
    fn call_label_names_several_arguments_and_collapses_spaces() {
        let args = Value::Object(vec![
            ("path".to_string(), text("a  b\n c")),
            ("offset".to_string(), Value::Number(2.0)),
        ]);
        assert_eq!(
            call_label(&plain(), "read_file", &args, 80),
            "read_file(path: a b c, offset: 2)"
        );
    }

    #[test]
    fn call_line_marks_the_call_with_a_bullet() {
        let args = Value::Object(vec![("path".to_string(), text("a.txt"))]);
        assert_eq!(call_line(&plain(), "read", &args, 80), "⏺ read(a.txt)");
        assert_eq!(
            call_line(&plain(), "read", &args, 12),
            "⏺ read\n  path\n    a.txt"
        );
    }

    #[test]
    fn call_line_lists_fields_when_a_value_has_several_lines() {
        let args = Value::Object(vec![("command".to_string(), text("a\nb"))]);
        assert_eq!(
            call_line(&plain(), "bash", &args, 80),
            "⏺ bash\n  command\n    a\n    b"
        );
    }

    #[test]
    fn call_fields_lists_each_argument_under_its_name() {
        let args = Value::Object(vec![
            ("command".to_string(), text("rm -rf /tmp/a")),
            ("description".to_string(), text("Remove a")),
            ("timeout".to_string(), Value::Number(5.0)),
        ]);
        assert_eq!(
            call_fields(&plain(), "bash", &args, 80),
            vec![
                "bash",
                "command",
                "  rm -rf /tmp/a",
                "description",
                "  Remove a",
                "timeout",
                "  5"
            ]
        );
    }

    #[test]
    fn call_fields_wraps_long_values_and_caps_rows() {
        let args = Value::Object(vec![("q".to_string(), text("aaaa bbbb cccc"))]);
        assert_eq!(
            call_fields(&plain(), "f", &args, 11),
            vec!["f", "q", "  aaaa bbbb", "  cccc"]
        );
        let many = (1..=20)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let args = Value::Object(vec![("q".to_string(), text(&many))]);
        let lines = call_fields(&plain(), "f", &args, 80);
        assert_eq!(lines.len(), 2 + FIELD_ROWS + 1);
        assert_eq!(lines.last().map(String::as_str), Some("  … +8 lines"));
    }

    #[test]
    fn call_label_cuts_long_arguments() {
        let args = Value::Object(vec![("q".to_string(), text("abcdefghijkl"))]);
        assert_eq!(call_label(&plain(), "f", &args, 8), "f(abcd…)");
    }

    #[test]
    fn result_preview_shows_three_lines_then_a_count() {
        let lines = result_preview(&plain(), "a\nb\nc\nd", false, 80);
        assert_eq!(
            lines,
            vec!["a", "b", "c", "… +1 line (click or ctrl+o to expand)"]
        );
    }

    #[test]
    fn full_result_keeps_every_line() {
        assert_eq!(
            result_full(&plain(), "a\nb\nc\nd\n", false),
            ["a", "b", "c", "d"]
        );
    }

    #[test]
    fn error_preview_is_marked_with_a_cross_not_only_red() {
        let lines = result_preview(&plain(), "boom\nmore", true, 80);
        assert_eq!(lines, vec!["✗ boom", "more"]);
    }

    #[test]
    fn a_long_error_still_fits_under_the_branch() {
        let lines = result_preview(&plain(), &"x".repeat(100), true, 40);
        assert_eq!(width(&lines[0]), 40 - BRANCH_INDENT);
    }

    #[test]
    fn a_hung_row_does_not_start_with_the_space_it_broke_at() {
        let rows = hang("  ⎿  abcdefghij klmnop", 15);
        assert_eq!(rows[1], "     klmnop");
    }

    #[test]
    fn diff_codes_fall_back_to_coloured_text_without_backgrounds() {
        let dark = Theme::new(Level::TrueColor).with_shade(Shade::Dark);
        assert_eq!(dark.diff_codes(Side::Added).line, "48;2;22;58;28");
        assert_eq!(dark.diff_codes(Side::Added).text, None);
        let basic = Theme::new(Level::Ansi16).diff_codes(Side::Removed);
        assert_eq!((basic.line, basic.text), ("", Some("31")));
        assert_eq!(plain().syntax_code(Kind::Keyword), "");
    }

    #[test]
    fn diff_preview_counts_changes_and_skips_headers() {
        let diff = "Index: f\n===\n--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n";
        let lines = result_preview(&plain(), diff, false, 80);
        assert_eq!(
            lines,
            vec!["Updated with 1 addition and 1 removal", "-old", "+new"]
        );
    }

    #[test]
    fn branch_hangs_under_the_first_line() {
        let lines = vec!["a".to_string(), "b".to_string()];
        assert_eq!(branch(&plain(), &lines), "  ⎿  a\n     b");
    }

    #[test]
    fn highlight_inverts_the_chosen_columns_in_one_plain_style() {
        assert_eq!(highlight("abcdef", 1, 3), "a\x1b[0m\x1b[7mbc\x1b[0mdef");
        assert_eq!(highlight("abc", 1, usize::MAX), "a\x1b[0m\x1b[7mbc\x1b[0m");
        assert_eq!(highlight("abc", 5, 9), "abc");
        assert_eq!(highlight("abc", 2, 2), "abc");
        assert_eq!(
            highlight("\x1b[36mab\x1b[39mc", 1, 2),
            "\x1b[36ma\x1b[0m\x1b[7mb\x1b[0m\x1b[36m\x1b[39mc"
        );
    }

    #[test]
    fn fold_cuts_long_rows_and_carries_the_style_over() {
        assert_eq!(fold("abc", 3), vec!["abc"]);
        assert_eq!(fold("abcdefg", 3), vec!["abc\x1b[0m", "def\x1b[0m", "g"]);
        assert_eq!(
            fold("\x1b[1mabcd\x1b[22m", 3),
            vec!["\x1b[1mabc\x1b[0m", "\x1b[1md\x1b[22m"]
        );
    }

    #[test]
    fn wrap_breaks_at_the_last_space_that_fits() {
        assert_eq!(wrap("hello world foo", 7), vec!["hello", "world", "foo"]);
    }

    #[test]
    fn wrap_cuts_long_words_and_keeps_empty_text() {
        assert_eq!(wrap("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
        assert_eq!(wrap("", 4), vec![""]);
        assert_eq!(wrap("ab", 0), vec!["a", "b"]);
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
    fn spread_puts_the_right_text_at_the_edge_when_it_fits() {
        assert_eq!(spread("ab", "cd", 10), "ab      cd");
        assert_eq!(spread("ab", "cd", 4), "ab");
    }

    #[test]
    fn window_keeps_the_selection_inside_the_visible_rows() {
        assert_eq!(window_around(10, 9, 8), 2..10);
        assert_eq!(window_around(3, 0, 8), 0..3);
        assert_eq!(window_around(10, 0, 8), 0..8);
    }
}
