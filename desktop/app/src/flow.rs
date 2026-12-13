//! The flow of the task over the session and the sessions side by side.

use crate::root::Root;
use desk::flow::{self, State};
use gpui::{Context, Div, FontWeight, div, prelude::*};

impl Root {
    /// História ✓ ─ Spec ⏸ você ─ Cenários …, when the session follows a task.
    pub fn flow_line(&self) -> Option<Div> {
        let theme = self.theme;
        let tab = self.tab()?;
        let stages = flow::stages(&tab.transcript, tab.pending.front());
        if stages.is_empty() {
            return None;
        }
        let count = stages.len();
        let steps = stages
            .into_iter()
            .enumerate()
            .map(|(at, (name, owner, state))| {
                let (mark, color, said) = match state {
                    State::Done => ("✓", theme.green, String::new()),
                    State::Current => ("⏺", theme.accent, format!(" · {owner}")),
                    State::Waiting => ("⏸", theme.yellow, " · você".to_string()),
                    State::Ahead => ("○", theme.dim, String::new()),
                };
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_color(color)
                    .when(matches!(state, State::Current | State::Waiting), |step| {
                        step.font_weight(FontWeight::BOLD)
                    })
                    .child(mark)
                    .child(format!("{name}{said}"))
                    .when(at + 1 < count, |step| {
                        step.child(div().px_1().text_color(theme.border).child("─"))
                    })
            });
        Some(
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .px_4()
                .py_2()
                .text_xs()
                .border_b_1()
                .border_color(theme.border)
                .children(steps)
                .children(
                    flow::task(&tab.transcript)
                        .map(|task| div().pl_3().text_color(theme.cyan).child(task.to_string())),
                ),
        )
    }

    pub fn chats(&mut self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let active = self.active;
        let beside = self
            .split
            .filter(|other| *other != active && *other < self.tabs.len());
        let mut row = div().flex().flex_1().min_h_0().child(self.chat(active, cx));
        if let Some(other) = beside {
            let title = self.tabs[other].title();
            row = row.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .border_l_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .id("beside-title")
                            .px_4()
                            .py_1()
                            .text_xs()
                            .cursor_pointer()
                            .text_color(theme.dim)
                            .bg(theme.surface)
                            .child(format!("{title} · clique para focar"))
                            .on_click(cx.listener(move |root, _, _, cx| {
                                root.split = Some(root.active);
                                root.active = other;
                                cx.notify();
                            })),
                    )
                    .child(self.chat(other, cx)),
            );
        }
        row
    }
}
