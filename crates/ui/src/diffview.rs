use std::ops::Range;

use super::syntax::{self, Kind, Lang, Span, State};
use super::theme::{DiffCodes, EXPAND_HINT, Side, Theme, plural};
use sys::diff::{Op, script};

const SHOWN_ROWS: usize = 24;
const REWRITTEN: f32 = 0.6;
const TAB: &str = "    ";

pub struct DiffView {
    pub path: String,
    pub created: bool,
    pub added: usize,
    pub removed: usize,
    pub rows: Vec<String>,
}

struct Hunk {
    old: usize,
    new: usize,
    lines: Vec<(char, String)>,
}

struct Ctx<'a> {
    theme: &'a Theme,
    lang: Option<&'static Lang>,
    digits: usize,
    columns: usize,
}

struct Cell {
    c: char,
    kind: Option<Kind>,
    emphasis: bool,
}

pub fn render(theme: &Theme, diff: &str, columns: usize) -> DiffView {
    let path = diff
        .lines()
        .find_map(|line| line.strip_prefix("+++ "))
        .unwrap_or_default()
        .to_string();
    let hunks = parse(diff);
    let count = |sign: char| {
        hunks
            .iter()
            .flat_map(|hunk| &hunk.lines)
            .filter(|(s, _)| *s == sign)
            .count()
    };
    let (added, removed) = (count('+'), count('-'));
    let ctx = Ctx {
        theme,
        lang: syntax::language(&path),
        digits: digits(&hunks),
        columns: columns.max(1),
    };
    let mut rows = Vec::new();
    for (index, hunk) in hunks.iter().enumerate() {
        if index > 0 {
            rows.push(theme.dim(&format!("{:>width$}", "⋮", width = ctx.digits)));
        }
        rows.extend(hunk_rows(&ctx, hunk));
    }
    let created = removed == 0 && hunks.first().is_some_and(|hunk| hunk.old == 0);
    DiffView {
        path,
        created,
        added,
        removed,
        rows,
    }
}

impl DiffView {
    pub fn summary(&self, theme: &Theme) -> String {
        let path = theme.bold(&self.path);
        if self.created {
            return format!("Wrote {} to {path}", plural(self.added, "line"));
        }
        let added = theme.green(&format!("+{}", self.added));
        let removed = theme.red(&format!("-{}", self.removed));
        format!("Updated {path} {added} {removed}")
    }

    pub fn question(&self) -> String {
        match self.created {
            true => format!("Do you want to create {}?", self.path),
            false => format!("Do you want to make this edit to {}?", self.path),
        }
    }

    pub fn folded(&self, theme: &Theme) -> (Vec<String>, Vec<String>) {
        let mut full = vec![self.summary(theme)];
        full.extend(self.rows.iter().cloned());
        let short = self.capped(theme, SHOWN_ROWS, full[..1].to_vec(), EXPAND_HINT);
        (short, full)
    }

    pub fn capped(
        &self,
        theme: &Theme,
        rows: usize,
        mut out: Vec<String>,
        hint: &str,
    ) -> Vec<String> {
        let hidden = self.rows.len().saturating_sub(rows);
        let rows = if hidden == 0 { self.rows.len() } else { rows };
        out.extend(self.rows.iter().take(rows).cloned());
        if hidden > 0 {
            let more = format!("… +{} {hint}", plural(hidden, "line"));
            out.push(theme.dim(more.trim_end()));
        }
        out
    }
}

pub fn target(diff: &str) -> Option<(&str, bool)> {
    let path = diff.lines().find_map(|line| line.strip_prefix("+++ "))?;
    let mut body = diff
        .lines()
        .filter(|line| !line.starts_with("--- ") && !line.starts_with("+++ "));
    let fresh = body.next()?.starts_with("@@ -0,0 ");
    let created = fresh && !body.any(|line| line.starts_with('-'));
    Some((path, created))
}

pub fn call_label(theme: &Theme, diff: &str) -> Option<String> {
    let (path, created) = target(diff)?;
    let verb = if created { "Write" } else { "Update" };
    Some(format!("{}({path})", theme.bold(verb)))
}

fn parse(diff: &str) -> Vec<Hunk> {
    let mut hunks: Vec<Hunk> = Vec::new();
    for line in diff.lines() {
        if line.starts_with("--- ") || line.starts_with("+++ ") {
            continue;
        }
        if let Some((old, new)) = hunk_start(line) {
            hunks.push(Hunk {
                old,
                new,
                lines: Vec::new(),
            });
            continue;
        }
        let Some(hunk) = hunks.last_mut() else {
            continue;
        };
        let mut chars = line.chars();
        let sign = chars
            .next()
            .filter(|c| matches!(c, '+' | '-'))
            .unwrap_or(' ');
        let text = if line.is_empty() { "" } else { chars.as_str() };
        hunk.lines.push((sign, text.replace('\t', TAB)));
    }
    hunks
}

fn hunk_start(line: &str) -> Option<(usize, usize)> {
    let ranges = line.strip_prefix("@@ -")?.split(" @@").next()?;
    let (old, new) = ranges.split_once(" +")?;
    let start = |range: &str| range.split(',').next()?.parse::<usize>().ok();
    Some((start(old)?, start(new)?))
}

fn digits(hunks: &[Hunk]) -> usize {
    let last = hunks
        .iter()
        .map(|hunk| hunk.old.max(hunk.new) + hunk.lines.len())
        .max()
        .unwrap_or(1);
    last.to_string().len()
}

fn hunk_rows(ctx: &Ctx, hunk: &Hunk) -> Vec<String> {
    let emphasis = emphasis(&hunk.lines);
    let (mut old_state, mut new_state) = (State::default(), State::default());
    let (mut old, mut new) = (hunk.old, hunk.new);
    let mut rows = Vec::new();
    for ((sign, text), emphasis) in hunk.lines.iter().zip(&emphasis) {
        let spans = match sign {
            '-' => highlight(ctx, text, &mut old_state),
            '+' => highlight(ctx, text, &mut new_state),
            _ => {
                highlight(ctx, text, &mut old_state);
                highlight(ctx, text, &mut new_state)
            }
        };
        let number = if *sign == '-' { old } else { new };
        let cells = cells(text, &spans, emphasis);
        rows.extend(line_rows(ctx, *sign, number, &cells));
        old += usize::from(*sign != '+');
        new += usize::from(*sign != '-');
    }
    rows
}

fn highlight(ctx: &Ctx, text: &str, state: &mut State) -> Vec<Span> {
    match ctx.lang {
        Some(lang) => syntax::spans(lang, text, state),
        None => Vec::new(),
    }
}

fn cells(text: &str, spans: &[Span], emphasis: &[Range<usize>]) -> Vec<Cell> {
    let mut spans = spans.iter().peekable();
    let mut cells = Vec::with_capacity(text.len());
    for (at, c) in text.char_indices() {
        while spans.next_if(|(range, _)| range.end <= at).is_some() {}
        let kind = spans
            .peek()
            .filter(|(range, _)| range.start <= at)
            .map(|(_, kind)| *kind);
        let emphasis = emphasis.iter().any(|range| range.contains(&at));
        cells.push(Cell { c, kind, emphasis });
    }
    cells
}

fn line_rows(ctx: &Ctx, sign: char, number: usize, cells: &[Cell]) -> Vec<String> {
    let gutter = ctx.digits + 3;
    let room = ctx.columns.saturating_sub(gutter).max(1);
    let codes = match sign {
        '-' => Some(ctx.theme.diff_codes(Side::Removed)),
        '+' => Some(ctx.theme.diff_codes(Side::Added)),
        _ => None,
    };
    let chunks: Vec<&[Cell]> = match cells.is_empty() {
        true => vec![&[]],
        false => cells.chunks(room).collect(),
    };
    chunks
        .iter()
        .enumerate()
        .map(|(index, chunk)| {
            let label = match index {
                0 => format!("{number:>width$} {sign} ", width = ctx.digits),
                _ => " ".repeat(gutter),
            };
            row(ctx, codes, &label, chunk, room)
        })
        .collect()
}

fn row(ctx: &Ctx, codes: Option<DiffCodes>, label: &str, chunk: &[Cell], room: usize) -> String {
    let theme = ctx.theme;
    let mut out = String::new();
    let line = codes.map_or("", |codes| codes.line);
    let mark = codes.map_or(theme.dim_code(), |codes| codes.mark);
    paint(&mut out, theme, &[mark, line], label);
    let mut start = 0;
    while start < chunk.len() {
        let same =
            |cell: &Cell| cell.kind == chunk[start].kind && cell.emphasis == chunk[start].emphasis;
        let end = start + chunk[start..].iter().take_while(|cell| same(cell)).count();
        let text: String = chunk[start..end].iter().map(|cell| cell.c).collect();
        let fg = match codes.and_then(|codes| codes.text) {
            Some(code) => code,
            None => chunk[start].kind.map_or("", |kind| theme.syntax_code(kind)),
        };
        let bg = match (codes, chunk[start].emphasis) {
            (Some(codes), true) => codes.emphasis,
            _ => line,
        };
        paint(&mut out, theme, &[fg, bg], &text);
        start = end;
    }
    if !line.is_empty() {
        paint(&mut out, theme, &[line], &" ".repeat(room - chunk.len()));
    }
    if theme.colored() {
        out.push_str("\x1b[0m");
    }
    out
}

fn paint(out: &mut String, theme: &Theme, codes: &[&str], text: &str) {
    if theme.colored() {
        out.push_str("\x1b[0");
        for code in codes.iter().filter(|code| !code.is_empty()) {
            out.push(';');
            out.push_str(code);
        }
        out.push('m');
    }
    out.push_str(text);
}

fn emphasis(lines: &[(char, String)]) -> Vec<Vec<Range<usize>>> {
    let mut out = vec![Vec::new(); lines.len()];
    let mut at = 0;
    while at < lines.len() {
        let start = at;
        at += lines[at..]
            .iter()
            .take_while(|(sign, _)| *sign == '-')
            .count();
        let middle = at;
        at += lines[at..]
            .iter()
            .take_while(|(sign, _)| *sign == '+')
            .count();
        let pairs = (middle - start).min(at - middle);
        for offset in 0..pairs {
            let (old, new) = changed(&lines[start + offset].1, &lines[middle + offset].1);
            out[start + offset] = old;
            out[middle + offset] = new;
        }
        at = at.max(start + 1);
    }
    out
}

fn changed(old: &str, new: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let (a, b) = (words(old), words(new));
    let a_text: Vec<&str> = a.iter().map(|range| &old[range.clone()]).collect();
    let b_text: Vec<&str> = b.iter().map(|range| &new[range.clone()]).collect();
    let (mut old_ranges, mut new_ranges) = (Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    for op in script(&a_text, &b_text) {
        match op {
            Op::Keep => (i, j) = (i + 1, j + 1),
            Op::Delete => {
                join(&mut old_ranges, a[i].clone(), old);
                i += 1;
            }
            Op::Insert => {
                join(&mut new_ranges, b[j].clone(), new);
                j += 1;
            }
        }
    }
    if rewritten(&old_ranges, old) || rewritten(&new_ranges, new) {
        return (Vec::new(), Vec::new());
    }
    (old_ranges, new_ranges)
}

fn join(ranges: &mut Vec<Range<usize>>, next: Range<usize>, text: &str) {
    if let Some(last) = ranges.last_mut()
        && text[last.end..next.start].trim().is_empty()
    {
        last.end = next.end;
        return;
    }
    if !text[next.clone()].trim().is_empty() {
        ranges.push(next);
    }
}

fn rewritten(ranges: &[Range<usize>], text: &str) -> bool {
    let total = text.trim().len();
    let changed: usize = ranges
        .iter()
        .map(|range| text[range.clone()].trim().len())
        .sum();
    total > 0 && changed as f32 > total as f32 * REWRITTEN
}

fn words(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        let group = class(c);
        let mut end = start + c.len_utf8();
        if group != 2 {
            while let Some((at, next)) = chars.next_if(|(_, next)| class(*next) == group) {
                end = at + next.len_utf8();
            }
        }
        out.push(start..end);
    }
    out
}

fn class(c: char) -> u8 {
    if c.is_alphanumeric() || c == '_' {
        0
    } else if c.is_whitespace() {
        1
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::{call_label, changed, render, target};
    use crate::theme::{Level, Shade, Theme, strip};

    const DIFF: &str = "--- a.rs\n+++ a.rs\n@@ -9,3 +9,3 @@\n a\n-let x = old(1);\n+let x = new(1);\n d\n@@ -40,1 +40,2 @@\n e\n+g\n";

    #[test]
    fn rows_carry_numbers_signs_and_hunk_breaks() {
        let view = render(&Theme::new(Level::Plain), DIFF, 80);
        assert_eq!(
            view.rows,
            vec![
                " 9   a",
                "10 - let x = old(1);",
                "10 + let x = new(1);",
                "11   d",
                " ⋮",
                "40   e",
                "41 + g",
            ]
        );
        assert_eq!((view.added, view.removed, view.created), (2, 1, false));
        assert_eq!(view.path, "a.rs");
    }

    #[test]
    fn the_call_is_named_by_what_it_does_to_the_file() {
        let plain = Theme::new(Level::Plain);
        assert_eq!(target(DIFF), Some(("a.rs", false)));
        assert_eq!(call_label(&plain, DIFF).unwrap(), "Update(a.rs)");
        let created = "--- n.rs\n+++ n.rs\n@@ -0,0 +1,1 @@\n+x\n";
        assert_eq!(call_label(&plain, created).unwrap(), "Write(n.rs)");
        assert_eq!(call_label(&plain, "nothing"), None);
    }

    #[test]
    fn only_the_changed_words_are_emphasised() {
        let (old, new) = changed("let x = old(1);", "let x = new(1);");
        let spans = |ranges: Vec<std::ops::Range<usize>>| {
            ranges.iter().map(|r| (r.start, r.end)).collect::<Vec<_>>()
        };
        assert_eq!((spans(old), spans(new)), (vec![(8, 11)], vec![(8, 11)]));
        let (old, new) = changed("abc", "xyz");
        assert!(old.is_empty() && new.is_empty());
    }

    #[test]
    fn long_lines_wrap_under_the_code_and_keep_their_background() {
        let theme = Theme::new(Level::TrueColor).with_shade(Shade::Dark);
        let diff = "--- f\n+++ f\n@@ -0,0 +1,1 @@\n+abcdefghij\n";
        let view = render(&theme, diff, 9);
        let plain: Vec<String> = view.rows.iter().map(|row| strip(row)).collect();
        assert_eq!(plain, vec!["1 + abcde", "    fghij"]);
        assert!(view.rows[1].starts_with("\x1b[0;38;2;110;205;125;48;2;22;58;28m    "));
        assert!(view.created);
    }

    #[test]
    fn changed_lines_get_syntax_colours_over_their_background() {
        let theme = Theme::new(Level::TrueColor).with_shade(Shade::Dark);
        let view = render(&theme, DIFF, 80);
        assert!(view.rows[2].contains("\x1b[0;38;2;198;120;221;48;2;22;58;28mlet"));
        assert!(view.rows[2].contains("\x1b[0;38;2;97;175;239;48;2;38;108;50mnew"));
    }

    #[test]
    fn capped_hides_the_rest_behind_a_hint() {
        let diff = format!("--- f\n+++ f\n@@ -0,0 +1,30 @@\n{}", "+x\n".repeat(30));
        let theme = Theme::new(Level::Plain);
        let view = render(&theme, &diff, 80);
        let (short, full) = view.folded(&theme);
        assert_eq!(full.len(), 31);
        assert_eq!(short.len(), 26);
        assert_eq!(short[0], "Wrote 30 lines to f");
    }
}
