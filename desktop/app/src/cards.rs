//! The decisions that wait at the end of the transcript: a tool to approve,
//! questions to answer, a folder to trust.

use crate::root::Root;
use crate::widgets::{button, code_block, key_hint};
use desk::{Answer, Pending};
use gpui::{AnyElement, Context, Div, FontWeight, div, prelude::*};

impl Root {
    pub fn card(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let tab = self.tab()?;
        let card = match tab.pending.front()? {
            Pending::Approve {
                tool,
                summary,
                preview,
                warning,
                ..
            } => {
                let buttons = div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        button("yes", "Sim", &theme, true)
                            .on_click(cx.listener(|root, _, _, cx| answer(root, Answer::Yes, cx))),
                    )
                    .child(key_hint("Y", &theme))
                    .child(
                        button("always", format!("Sempre para {tool}"), &theme, false).on_click(
                            cx.listener(|root, _, _, cx| answer(root, Answer::Always, cx)),
                        ),
                    )
                    .child(key_hint("A", &theme))
                    .child(
                        button("no", "Não", &theme, false)
                            .on_click(cx.listener(|root, _, _, cx| answer(root, Answer::No, cx))),
                    )
                    .child(key_hint("N", &theme));
                frame(&theme)
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(format!("Permitir {summary}?")),
                    )
                    .children(
                        warning
                            .clone()
                            .map(|warning| div().text_color(theme.orange).child(warning)),
                    )
                    .children(
                        preview
                            .as_deref()
                            .map(|preview| code_block(preview, &theme)),
                    )
                    .child(buttons)
            }
            Pending::Ask { questions, .. } => self.asking(questions, cx),
            Pending::Review { .. } => return None,
        };
        Some(card.into_any_element())
    }

    fn asking(&self, questions: &[desk::Asked], cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let Some(tab) = self.tab() else {
            return div();
        };
        let at = tab.choosing.question.min(questions.len().saturating_sub(1));
        let Some(question) = questions.get(at) else {
            return div();
        };
        let picked = tab.choosing.picked.get(at).cloned().unwrap_or_default();
        let tabs = questions.iter().enumerate().map(|(place, each)| {
            div()
                .id(("question", place))
                .px_2()
                .cursor_pointer()
                .border_b_2()
                .border_color(if place == at {
                    theme.accent
                } else {
                    theme.surface
                })
                .child(each.header.clone())
                .on_click(cx.listener(move |root, _, _, cx| {
                    root.switch_question(place);
                    cx.notify();
                }))
        });
        let multi = question.multi;
        let choices = question
            .choices
            .iter()
            .enumerate()
            .map(|(index, (label, about))| {
                let chosen = picked.contains(&index);
                div()
                    .id(("choice", index))
                    .flex()
                    .gap_2()
                    .p_2()
                    .rounded_md()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if chosen { theme.accent } else { theme.border })
                    .when(label.ends_with("(Recommended)"), |row| {
                        row.bg(crate::theme::Theme::faint(theme.accent))
                    })
                    .child(key_hint(&format!("{}", index + 1), &theme))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(label.clone()))
                            .child(div().text_sm().text_color(theme.dim).child(about.clone())),
                    )
                    .on_click(cx.listener(move |root, _, _, cx| {
                        if let Some(tab) = root.tab_mut() {
                            tab.toggle(index, multi);
                        }
                        cx.notify();
                    }))
            });
        frame(&theme)
            .child(div().flex().gap_2().children(tabs))
            .child(div().font_weight(FontWeight::BOLD).child(question.text.clone()))
            .children(choices)
            .child(div().text_sm().text_color(theme.dim).child("Outro: escreva no editor abaixo. ⏎ envia todas as respostas, ⇥ troca de pergunta, esc dispensa."))
            .child(button("send-answers", "Responder", &theme, true).on_click(cx.listener(|root, _, _, cx| {
                root.submit_answers();
                cx.notify();
            })))
    }

    fn trust_card(&self, folder: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        frame(&theme)
            .child(div().font_weight(FontWeight::BOLD).child("Você confia nos arquivos desta pasta?"))
            .child(div().font_family(crate::theme::MONO).child(folder.to_string()))
            .child(div().text_sm().text_color(theme.dim).child("Os repositórios dela trazem skills, agentes, configurações ou hooks em .agents/, e hooks rodam comandos neste computador. Confie só se souber de onde vieram os arquivos."))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(button("trust", "Sim, confiar", &theme, true).on_click(cx.listener(|root, _, _, cx| {
                        root.trusted(true);
                        cx.notify();
                    })))
                    .child(button("distrust", "Não, abrir sem eles", &theme, false).on_click(cx.listener(|root, _, _, cx| {
                        root.trusted(false);
                        cx.notify();
                    }))),
            )
    }

    pub fn trust_view(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let folder = self.trust.clone()?;
        let theme = self.theme;
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(crate::theme::Theme::faint(theme.background))
                .child(div().w(gpui::px(560.)).child(self.trust_card(&folder, cx)))
                .into_any_element(),
        )
    }

    pub fn switch_question(&mut self, place: usize) {
        let draft = std::mem::take(&mut self.draft);
        if let Some(tab) = self.tab_mut() {
            tab.type_answer(&draft);
            tab.choosing.question = place;
            let typed = tab.choosing.typed.get(place).cloned().unwrap_or_default();
            self.draft = typed;
        }
    }

    pub fn submit_answers(&mut self) {
        let draft = std::mem::take(&mut self.draft);
        if let Some(tab) = self.tab_mut() {
            tab.type_answer(&draft);
            tab.answer();
        }
    }
}

fn answer(root: &mut Root, answer: Answer, cx: &mut Context<Root>) {
    if let Some(tab) = root.tab_mut() {
        tab.approve(answer);
    }
    cx.notify();
}

fn frame(theme: &crate::theme::Theme) -> Div {
    div()
        .mx_3()
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(theme.yellow)
        .bg(theme.surface)
}
