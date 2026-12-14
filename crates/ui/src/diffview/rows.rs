use std::ops::Range;

use super::emphasis::emphasis;
use super::{Ctx, Hunk};
use crate::syntax::{self, Kind, Span, State};
use crate::theme::{self, DiffCodes, Side, Theme};

struct Cell {
    c: char,
    kind: Option<Kind>,
    emphasis: bool,
}

pub(super) fn hunk_rows(ctx: &Ctx, hunk: &Hunk) -> Vec<String> {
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
    split(cells, room)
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

fn split(cells: &[Cell], room: usize) -> Vec<&[Cell]> {
    let mut chunks = Vec::new();
    let mut rest = cells;
    while span(rest) > room {
        let shown: Vec<char> = rest.iter().map(|cell| cell.c).collect();
        let (head, tail) = rest.split_at(theme::cut(&shown, room));
        chunks.push(head);
        rest = tail;
    }
    if !rest.is_empty() || chunks.is_empty() {
        chunks.push(rest);
    }
    chunks
}

fn span(cells: &[Cell]) -> usize {
    cells.iter().map(|cell| theme::cell_width(cell.c)).sum()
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
        paint(
            &mut out,
            theme,
            &[line],
            &" ".repeat(room.saturating_sub(span(chunk))),
        );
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
