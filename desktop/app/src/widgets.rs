use crate::theme::{MONO, Theme};
use desk::draft::Draft;
use gpui::{Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*, px};

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    theme: &Theme,
    primary: bool,
) -> Stateful<Div> {
    let (background, color) = match primary {
        true => (theme.accent, theme.background),
        false => (theme.raised, theme.text),
    };
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_md()
        .cursor_pointer()
        .border_1()
        .border_color(theme.border)
        .bg(background)
        .text_color(color)
        .text_sm()
        .hover(|style| style.opacity(0.85))
        .child(label.into())
}

/// Height of a line of the editor, fixed so a click maps to its line.
pub const LINE: f32 = 20.;

/// The editor's text with its caret where the cursor is and the selection
/// shaded; a secret shows as dots.
pub fn draft_view(draft: &Draft, theme: &Theme, secret: bool, hint: &str) -> Div {
    let caret = || div().w(px(2.)).h(px(16.)).bg(theme.accent);
    if draft.is_empty() {
        return div()
            .flex()
            .items_center()
            .gap_1()
            .h(px(LINE))
            .child(caret())
            .child(div().text_color(theme.dim).child(hint.to_string()));
    }
    let selection = draft.selection().unwrap_or(draft.cursor..draft.cursor);
    let shown = |piece: &str| match secret {
        true => "•".repeat(piece.chars().count()),
        false => piece.to_string(),
    };
    let mut rows: Vec<Div> = Vec::new();
    let mut start = 0;
    for line in draft.text.split('\n') {
        let end = start + line.len();
        let mut cuts = vec![
            start,
            end,
            selection.start.clamp(start, end),
            selection.end.clamp(start, end),
            draft.cursor.clamp(start, end),
        ];
        cuts.sort_unstable();
        cuts.dedup();
        let mut row = div().flex().items_center().h(px(LINE)).whitespace_nowrap();
        for pair in cuts.windows(2) {
            if pair[0] == draft.cursor {
                row = row.child(caret());
            }
            let piece = div().child(shown(&draft.text[pair[0]..pair[1]]));
            row = row.child(match selection.contains(&pair[0]) {
                true => piece.bg(Theme::faint(theme.accent)),
                false => piece,
            });
        }
        if draft.cursor == end {
            row = row.child(caret());
        }
        rows.push(row);
        start = end + 1;
    }
    div().flex().flex_col().children(rows)
}

pub fn key_hint(key: &str, theme: &Theme) -> Div {
    div()
        .px_1()
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .text_xs()
        .font_family(MONO)
        .text_color(theme.dim)
        .child(key.to_string())
}

pub fn code_block(text: &str, theme: &Theme) -> Div {
    div()
        .w_full()
        .p_2()
        .rounded_md()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .font_family(MONO)
        .text_sm()
        .children(text.lines().map(|line| div().child(line.to_string())))
}

/// A light Markdown: headings, lists, quotes and fenced code; the rest as paragraphs.
pub fn markdown(text: &str, theme: &Theme) -> Div {
    let mut blocks: Vec<Div> = Vec::new();
    let mut fence: Option<String> = None;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            match fence.take() {
                Some(code) => blocks.push(code_block(&code, theme)),
                None => fence = Some(String::new()),
            }
            continue;
        }
        if let Some(code) = fence.as_mut() {
            code.push_str(line);
            code.push('\n');
            continue;
        }
        blocks.push(prose(line, theme));
    }
    if let Some(code) = fence {
        blocks.push(code_block(&code, theme));
    }
    div().flex().flex_col().gap_1().children(blocks)
}

fn prose(line: &str, theme: &Theme) -> Div {
    let trimmed = line.trim_start();
    let heading = trimmed.chars().take_while(|each| *each == '#').count();
    if heading > 0 && trimmed[heading..].starts_with(' ') {
        let size = if heading == 1 { px(20.) } else { px(16.) };
        return div()
            .pt_2()
            .text_size(size)
            .font_weight(FontWeight::BOLD)
            .text_color(theme.text)
            .child(trimmed[heading..].trim().to_string());
    }
    if let Some(item) = trimmed.strip_prefix("- ").or(trimmed.strip_prefix("* ")) {
        return div()
            .flex()
            .gap_2()
            .pl_2()
            .child(div().text_color(theme.dim).child("•"))
            .child(div().flex_1().child(item.to_string()));
    }
    if let Some(quote) = trimmed.strip_prefix("> ") {
        return div()
            .pl_2()
            .border_l_2()
            .border_color(theme.accent)
            .text_color(theme.dim)
            .child(quote.to_string());
    }
    if trimmed.starts_with('|') {
        return div().font_family(MONO).text_sm().child(line.to_string());
    }
    match trimmed.is_empty() {
        true => div().h_2(),
        false => div().child(line.to_string()),
    }
}
