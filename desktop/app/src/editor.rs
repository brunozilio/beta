//! The prompt box: the draft with its caret, the / and @ suggestions above
//! it, pasted images and the queue.

use crate::root::Root;
use crate::theme::{MONO, Theme};
use crate::widgets::{draft_view, key_hint};
use desk::Pending;
use gpui::{
    Context, Div, ElementInputHandler, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point,
    canvas, div, prelude::*, px,
};

fn hint(busy: bool) -> &'static str {
    match busy {
        true => "O agente está trabalhando; o que você escrever entra na fila",
        false => "Peça algo, / para comandos, @ para arquivos, ! para shell",
    }
}

impl Root {
    /// Keeps where the text is drawn, so a click can find its line and column.
    fn measured(&self) -> impl IntoElement {
        let held = self.text_box.clone();
        canvas(
            move |bounds, window, _| {
                // The style here is the one the text inherits: its font and size.
                let style = window.text_style();
                let size = style.font_size.to_pixels(window.rem_size());
                let system = window.text_system();
                let advance = system.em_advance(system.resolve_font(&style.font()), size);
                held.set(advance.ok().map(|advance| (bounds, advance)));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    /// Places the cursor where the mouse is; with `extend`, selects up to it.
    pub fn click(&mut self, position: Point<Pixels>, extend: bool) {
        let Some((bounds, advance)) = self.text_box.get() else {
            return;
        };
        let x = (position.x - bounds.origin.x).max(px(0.)) / advance;
        let y = (position.y - bounds.origin.y).max(px(0.)) / px(crate::widgets::LINE);
        self.draft.place(y as usize, x.round() as usize, extend);
    }

    fn secret(&self) -> bool {
        let Some(tab) = self.tab() else {
            return false;
        };
        match tab.pending.front() {
            Some(Pending::Ask { questions, .. }) => questions
                .get(tab.choosing.question)
                .is_some_and(|asked| asked.secret),
            _ => false,
        }
    }

    fn suggestion_list(&self, theme: &Theme) -> Option<Div> {
        let suggestions = self.suggestions();
        if suggestions.is_empty() || self.unsuggested {
            return None;
        }
        let rows = suggestions
            .into_iter()
            .enumerate()
            .map(|(at, (name, about))| {
                div()
                    .flex()
                    .gap_3()
                    .px_2()
                    .rounded_sm()
                    .when(at == self.suggested, |row| row.bg(theme.raised))
                    .child(div().text_color(theme.accent).child(name))
                    .child(div().flex_1().truncate().text_color(theme.dim).child(about))
            });
        Some(
            div()
                .flex()
                .flex_col()
                .pb_2()
                .border_b_1()
                .border_color(theme.border)
                .text_sm()
                .children(rows),
        )
    }

    pub fn editor(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let (entity, focus) = (cx.entity(), self.focus.clone());
        let input = canvas(
            |_, _, _| {},
            move |bounds, (), window, cx| {
                window.handle_input(&focus, ElementInputHandler::new(bounds, entity), cx);
            },
        )
        .absolute()
        .size_full();
        let busy = self.tab().is_some_and(|tab| tab.transcript.busy);
        let queued = self
            .tab()
            .map_or(0, |tab| tab.queued.len().saturating_sub(usize::from(busy)));
        let attached = self
            .tab()
            .and_then(|tab| tab.handle.as_ref())
            .map_or(0, |handle| handle.attached());
        div()
            .relative()
            .child(input)
            .m_3()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(if busy { theme.accent } else { theme.border })
            .bg(theme.surface)
            .font_family(MONO)
            .flex()
            .flex_col()
            .gap_2()
            .children(self.suggestion_list(&theme))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().text_color(theme.accent).child("❯"))
                    .child(
                        div()
                            .id("draft")
                            .relative()
                            .flex_1()
                            .cursor_text()
                            .child(self.measured())
                            .child(draft_view(&self.draft, &theme, self.secret(), hint(busy)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|root, event: &MouseDownEvent, _, cx| {
                                    root.click(event.position, event.modifiers.shift);
                                    cx.notify();
                                }),
                            )
                            .on_mouse_move(cx.listener(|root, event: &MouseMoveEvent, _, cx| {
                                if event.pressed_button == Some(MouseButton::Left) {
                                    root.click(event.position, true);
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .text_xs()
                    .text_color(theme.dim)
                    .children((attached > 0).then(|| {
                        div()
                            .px_1()
                            .rounded_sm()
                            .bg(theme.raised)
                            .text_color(theme.cyan)
                            .child(format!("▣ {attached} imagem(ns)"))
                    }))
                    .child(key_hint("⏎", &theme))
                    .child("enviar")
                    .child(key_hint("⇧⏎", &theme))
                    .child("nova linha")
                    .child(key_hint("⌘K", &theme))
                    .child("paleta")
                    .child(key_hint("⌘\\", &theme))
                    .child("lado a lado")
                    .child(key_hint("esc", &theme))
                    .child("interromper")
                    .children((queued > 0).then(|| {
                        div()
                            .text_color(theme.yellow)
                            .child(format!("⏵ {queued} na fila"))
                    })),
            )
    }
}
