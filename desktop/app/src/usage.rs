//! Tokens and cost of the session, turn by turn.

use crate::root::Root;
use crate::theme::MONO;
use desk::flow;
use gpui::{AnyElement, div, prelude::*, px};

const BAR_HEIGHT: f32 = 96.;
const TURNS_SHOWN: usize = 40;

impl Root {
    pub fn usage(&self) -> AnyElement {
        let theme = self.theme;
        let Some(tab) = self.tab() else {
            return div().into_any_element();
        };
        let calls = tab
            .transcript
            .items
            .iter()
            .filter(|item| matches!(item, desk::Item::Call(_)))
            .count();
        let costs = flow::costs(&tab.transcript);
        let total: f64 = costs.iter().sum();
        let highest = costs.iter().copied().fold(0.0_f64, f64::max).max(0.0001);
        let shown = &costs[costs.len().saturating_sub(TURNS_SHOWN)..];
        let bars = shown.iter().map(|cost| {
            let height = (cost / highest) as f32 * BAR_HEIGHT;
            div()
                .flex_1()
                .max_w(px(14.))
                .h(px(height.max(2.)))
                .rounded_t_sm()
                .bg(theme.accent)
        });
        let line = |name: &str, value: String| {
            div()
                .flex()
                .child(div().flex_1().text_color(theme.dim).child(name.to_string()))
                .child(div().font_family(MONO).child(value))
        };
        let all: f64 = self
            .tabs
            .iter()
            .map(|each| flow::costs(&each.transcript).iter().sum::<f64>())
            .sum();
        self.scrolled("usage")
            .gap_2()
            .child(line("Custo desta sessão", format!("${total:.4}")))
            .child(line("Custo das sessões abertas", format!("${all:.4}")))
            .child(line("Turnos", costs.len().to_string()))
            .child(line(
                "Contexto (último envio)",
                format!("{} tokens", tab.transcript.input),
            ))
            .child(line(
                "Saída na sessão",
                format!("{} tokens", tab.transcript.output),
            ))
            .child(line("Chamadas de ferramenta", calls.to_string()))
            .child(
                div()
                    .pt_3()
                    .text_xs()
                    .text_color(theme.dim)
                    .child("Custo por turno"),
            )
            .child(
                div()
                    .h(px(BAR_HEIGHT))
                    .flex()
                    .items_end()
                    .gap(px(2.))
                    .border_b_1()
                    .border_color(theme.border)
                    .children(bars),
            )
            .into_any_element()
    }
}
