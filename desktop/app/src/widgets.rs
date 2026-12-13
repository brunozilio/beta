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

/// The editor's text with its caret where the cursor is; a secret shows as dots.
pub fn draft_view(draft: &Draft, theme: &Theme, secret: bool, hint: &str) -> Div {
    let caret = || div().w(px(2.)).h(px(16.)).bg(theme.accent);
    if draft.is_empty() {
        return div()
            .flex()
            .items_center()
            .gap_1()
            .child(caret())
            .child(div().text_color(theme.dim).child(hint.to_string()));
    }
    let masked = |text: &str| match secret {
        true => "•".repeat(text.chars().count()),
        false => text.to_string(),
    };
    let before = masked(draft.before());
    let after = masked(draft.after());
    let lines_before: Vec<&str> = before.split('\n').collect();
    let lines_after: Vec<&str> = after.split('\n').collect();
    let mut rows: Vec<Div> = Vec::new();
    let last = lines_before.len() - 1;
    for (at, line) in lines_before.iter().enumerate() {
        if at < last {
            rows.push(div().min_h(px(18.)).child(line.to_string()));
        }
    }
    rows.push(
        div()
            .flex()
            .items_center()
            .min_h(px(18.))
            .child(lines_before[last].to_string())
            .child(caret())
            .child(lines_after[0].to_string()),
    );
    rows.extend(
        lines_after[1..]
            .iter()
            .map(|line| div().min_h(px(18.)).child(line.to_string())),
    );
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
