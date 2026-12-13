use crate::root::Root;
use crate::theme::{MONO, SANS};
use gpui::{Context, Div, Window, div, prelude::*, px};

impl Render for Root {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let gate = self.gate(cx);
        let sheet = self.sheet(cx);
        let palette = self.palette_view(cx);
        let trust = self.trust_view(cx);
        div()
            .id("root")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.text)
            .font_family(SANS)
            .text_size(px(crate::theme::TEXT_SIZE))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(cx))
                    .child(self.center(cx))
                    .child(self.panel(cx)),
            )
            .child(self.status())
            .children(trust)
            .children(gate)
            .children(sheet)
            .children(palette)
    }
}

impl Root {
    fn center(&mut self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .border_l_1()
            .border_r_1()
            .border_color(theme.border)
            .child(self.tabs_bar(cx))
            .children(self.flow_line())
            .child(self.chats(cx))
            .children(self.card(cx))
            .child(self.editor(cx))
    }

    fn tabs_bar(&mut self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let tabs = self.tabs.iter().enumerate().map(|(at, tab)| {
            let active = at == self.active;
            let mark = match (tab.pending.is_empty(), tab.transcript.busy) {
                (false, _) => ("⏸", theme.yellow),
                (true, true) => ("⏺", theme.accent),
                (true, false) => ("●", theme.dim),
            };
            div()
                .id(("tab", at))
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .cursor_pointer()
                .border_b_2()
                .border_color(if active { theme.accent } else { theme.surface })
                .text_color(if active { theme.text } else { theme.dim })
                .child(div().text_color(mark.1).child(mark.0))
                .child(tab.title())
                .child(
                    div()
                        .id(("close", at))
                        .text_color(theme.dim)
                        .hover(|style| style.text_color(theme.red))
                        .child("×")
                        .on_click(cx.listener(move |root, _, _, cx| {
                            root.close(at);
                            cx.notify();
                        })),
                )
                .on_click(cx.listener(move |root, _, _, cx| {
                    root.active = at;
                    cx.notify();
                }))
        });
        div()
            .flex()
            .bg(theme.surface)
            .border_b_1()
            .border_color(theme.border)
            .children(tabs)
    }

    fn status(&self) -> Div {
        let theme = self.theme;
        let Some(tab) = self.tab() else {
            return div().h(px(24.)).bg(theme.surface);
        };
        let tokens = tab.transcript.input;
        let state = match (&tab.ended, tab.transcript.busy) {
            (Some(ended), _) => ended.clone(),
            (None, true) => tab
                .transcript
                .running
                .as_deref()
                .and_then(|running| running.lines().last())
                .map_or_else(|| "trabalhando…".to_string(), str::to_string),
            (None, false) => "pronto".to_string(),
        };
        div()
            .flex()
            .gap_4()
            .px_3()
            .py_1()
            .bg(theme.surface)
            .border_t_1()
            .border_color(theme.border)
            .text_xs()
            .font_family(MONO)
            .text_color(theme.dim)
            .child(div().text_color(theme.accent).child(format!("✻ {state}")))
            .child(
                div()
                    .text_color(theme.blue)
                    .child(format!("⎇ {}", tab.branch)),
            )
            .child(format!("contexto {}k", tokens / 1000))
            .child(format!("saída {}k", tab.transcript.output / 1000))
            .children(
                self.problem
                    .clone()
                    .map(|problem| div().text_color(theme.red).child(problem)),
            )
            .child(div().flex_1())
            .child(tab.root.clone())
    }
}
