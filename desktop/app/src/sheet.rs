//! The screens of the slash commands (/status, /usage, /context, /config,
//! /plugins, /memory, /metrics…): the terminal draws them as tabs of lines,
//! the window as a sheet over the session, one tab per page.

use crate::root::Root;
use crate::theme::{MONO, Theme};
use crate::widgets::{button, key_hint};
use desk::Pending;
use gpui::{AnyElement, Context, Div, FontWeight, div, prelude::*, px};

/// A line drawn by what it looks like: a heading, a bar, a "name  value" row.
fn line(text: &str, theme: &Theme) -> Div {
    let trimmed = text.trim_end();
    if trimmed
        .chars()
        .any(|each| matches!(each, '█' | '░' | '▓' | '▒'))
    {
        return div().text_color(theme.accent).child(trimmed.to_string());
    }
    if !trimmed.is_empty() && !trimmed.starts_with(' ') && !trimmed.contains("  ") {
        return div()
            .pt_2()
            .font_weight(FontWeight::BOLD)
            .text_color(theme.text)
            .child(trimmed.to_string());
    }
    let parts: Vec<&str> = trimmed.trim_start().splitn(2, "  ").collect();
    match parts.as_slice() {
        [name, value] => div()
            .flex()
            .gap_4()
            .child(
                div()
                    .w(px(180.))
                    .flex_none()
                    .text_color(theme.dim)
                    .child(name.to_string()),
            )
            .child(div().flex_1().child(value.trim().to_string())),
        _ => div().min_h(px(18.)).child(trimmed.to_string()),
    }
}

impl Root {
    pub fn sheet(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let Some(Pending::Sheet { tabs, .. }) = self.tab()?.pending.front() else {
            return None;
        };
        let tabs = tabs.clone();
        let page = self.sheet_page.min(tabs.len().saturating_sub(1));
        let names = tabs.iter().enumerate().map(|(at, (name, _))| {
            div()
                .id(("sheet-tab", at))
                .px_3()
                .py_1()
                .cursor_pointer()
                .border_b_2()
                .border_color(if at == page {
                    theme.accent
                } else {
                    theme.surface
                })
                .child(name.clone())
                .on_click(cx.listener(move |root, _, _, cx| {
                    root.sheet_page = at;
                    cx.notify();
                }))
        });
        let lines = tabs.get(page).map(|tab| tab.1.clone()).unwrap_or_default();
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .justify_center()
                .items_center()
                .bg(Theme::faint(theme.background))
                .child(
                    div()
                        .w(px(760.))
                        .max_h(px(640.))
                        .flex()
                        .flex_col()
                        .rounded_lg()
                        .shadow_lg()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.surface)
                        .child(
                            div()
                                .flex()
                                .border_b_1()
                                .border_color(theme.border)
                                .children(names),
                        )
                        .child(
                            div()
                                .id("sheet")
                                .flex_1()
                                .overflow_y_scroll()
                                .p_4()
                                .font_family(MONO)
                                .text_sm()
                                .children(lines.iter().map(|each| line(each, &theme))),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .p_3()
                                .border_t_1()
                                .border_color(theme.border)
                                .text_xs()
                                .text_color(theme.dim)
                                .child(key_hint("←→", &theme))
                                .child("páginas")
                                .child(div().flex_1())
                                .child(button("sheet-close", "Fechar", &theme, true).on_click(
                                    cx.listener(|root, _, _, cx| {
                                        root.sheet_page = 0;
                                        if let Some(tab) = root.tab_mut() {
                                            tab.dismiss();
                                        }
                                        cx.notify();
                                    }),
                                ))
                                .child(key_hint("esc", &theme)),
                        ),
                )
                .into_any_element(),
        )
    }
}
