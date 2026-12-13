//! A human gate: the document the agent asks approval for (ExitPlanMode,
//! Present), full screen, one tab per file. A click on a paragraph quotes it
//! in the editor, so a change request points at what it is about.

use crate::root::Root;
use crate::theme::Theme;
use crate::widgets::{button, key_hint, markdown};
use desk::{Pending, Verdict};
use gpui::{AnyElement, Context, FontWeight, div, prelude::*, px};

const BYPASS: &str = "Aprovar e seguir sem pedir permissão";
const MANUAL: &str = "Aprovar e revisar cada edição";

impl Root {
    pub fn gate(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let tab = self.tab()?;
        let Some(Pending::Review { pages, .. }) = tab.pending.front() else {
            return None;
        };
        let page = self.file.min(pages.len().saturating_sub(1));
        let (name, text) = pages.get(page)?.clone();
        let tabs = pages.iter().enumerate().map(|(at, (name, _))| {
            let title = if name.is_empty() {
                "Plano".to_string()
            } else {
                name.clone()
            };
            div()
                .id(("page", at))
                .px_3()
                .py_1()
                .cursor_pointer()
                .border_b_2()
                .border_color(if at == page {
                    theme.accent
                } else {
                    theme.surface
                })
                .child(title)
                .on_click(cx.listener(move |root, _, _, cx| {
                    root.file = at;
                    cx.notify();
                }))
        });
        let outline = text
            .lines()
            .filter(|line| line.starts_with('#'))
            .map(|line| {
                div()
                    .text_sm()
                    .text_color(theme.dim)
                    .truncate()
                    .child(line.trim_start_matches('#').trim().to_string())
            });
        let paragraphs = text.split("\n\n").enumerate().map(|(at, paragraph)| {
            let quoted = paragraph.to_string();
            div()
                .id(("paragraph", at))
                .p_1()
                .rounded_md()
                .cursor_pointer()
                .hover(|style| style.bg(Theme::faint(theme.accent)))
                .child(markdown(paragraph, &theme))
                .on_click(cx.listener(move |root, _, _, cx| {
                    root.quote(&quoted);
                    cx.notify();
                }))
        });
        let comment = div()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .font_family(crate::theme::MONO)
            .text_sm()
            .child(crate::widgets::draft_view(
                &self.draft,
                &theme,
                false,
                "Clique num trecho para citá-lo e escreva aqui o que mudar.",
            ));
        let buttons = div()
            .flex()
            .gap_2()
            .items_center()
            .child(
                button("bypass", BYPASS, &theme, true)
                    .on_click(cx.listener(|root, _, _, cx| decide(root, Verdict::Bypass, cx))),
            )
            .child(key_hint("⌘⏎", &theme))
            .child(
                button("manual", MANUAL, &theme, false)
                    .on_click(cx.listener(|root, _, _, cx| decide(root, Verdict::Manual, cx))),
            )
            .child(
                button("change", "Pedir mudança", &theme, false).on_click(cx.listener(
                    |root, _, _, cx| {
                        let asked = root.draft.take();
                        decide(root, Verdict::Change(asked), cx);
                    },
                )),
            )
            .child(key_hint("⏎", &theme))
            .child(div().flex_1())
            .child(
                button("dismiss", "Fechar", &theme, false).on_click(cx.listener(
                    |root, _, _, cx| {
                        if let Some(tab) = root.tab_mut() {
                            tab.dismiss();
                        }
                        cx.notify();
                    },
                )),
            );
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .bg(theme.background)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_4()
                        .py_2()
                        .bg(theme.surface)
                        .border_b_1()
                        .border_color(theme.border)
                        .child(div().text_color(theme.yellow).child("⏸ Portão"))
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .child(if name.is_empty() {
                                    "Aprovação do plano".to_string()
                                } else {
                                    name.clone()
                                }),
                        )
                        .child(div().flex().children(tabs)),
                )
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .child(
                            div()
                                .w(px(240.))
                                .p_4()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .bg(theme.surface)
                                .children(outline),
                        )
                        .child(
                            div()
                                .id("document")
                                .flex_1()
                                .overflow_y_scroll()
                                .px_8()
                                .py_6()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .children(paragraphs),
                        ),
                )
                .child(
                    div()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .border_t_1()
                        .border_color(theme.border)
                        .child(comment)
                        .child(buttons),
                )
                .into_any_element(),
        )
    }

    pub fn quote(&mut self, paragraph: &str) {
        let first = paragraph
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or_default();
        self.draft.end();
        if !self.draft.is_empty() && !self.draft.text.ends_with('\n') {
            self.draft.insert("\n");
        }
        self.draft.insert(&format!("> {}\n", first.trim()));
    }

    pub fn reviewing(&self) -> bool {
        self.tab()
            .is_some_and(|tab| matches!(tab.pending.front(), Some(Pending::Review { .. })))
    }
}

pub fn decide(root: &mut Root, verdict: Verdict, cx: &mut Context<Root>) {
    if let Some(tab) = root.tab_mut() {
        tab.verdict(verdict);
    }
    root.file = 0;
    cx.notify();
}
