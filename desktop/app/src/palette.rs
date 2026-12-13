//! ⌘K / Ctrl+K: every slash command of the session and the window's own actions.

use crate::root::Root;
use crate::theme::MONO;
use gpui::{AnyElement, Context, div, prelude::*, px};

const SHOWN: usize = 12;

#[derive(Debug, Clone, Default)]
pub struct Palette {
    pub query: String,
    pub selected: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Command(String),
    Theme,
    Rescan,
    Interrupt,
    Split,
    SideBySide,
    Session(usize),
}

impl Root {
    pub fn actions(&self) -> Vec<(String, String, Action)> {
        let mut all = vec![
            (
                "Alternar tema claro/escuro".to_string(),
                String::new(),
                Action::Theme,
            ),
            (
                "Recarregar repositórios e worktrees".to_string(),
                String::new(),
                Action::Rescan,
            ),
            (
                "Interromper o agente".to_string(),
                "esc".to_string(),
                Action::Interrupt,
            ),
            (
                "Sessões lado a lado".to_string(),
                "⌘\\".to_string(),
                Action::Split,
            ),
            (
                "Diff lado a lado / unificado".to_string(),
                "⌘D".to_string(),
                Action::SideBySide,
            ),
        ];
        all.extend(self.tabs.iter().enumerate().map(|(at, tab)| {
            (
                format!("Ir para {}", tab.title()),
                format!("⌘{}", at + 1),
                Action::Session(at),
            )
        }));
        if let Some(tab) = self.tab() {
            all.extend(
                tab.menu.iter().map(|(name, about)| {
                    (name.clone(), about.clone(), Action::Command(name.clone()))
                }),
            );
        }
        let query = self
            .palette
            .as_ref()
            .map(|palette| palette.query.to_lowercase())
            .unwrap_or_default();
        all.retain(|(name, about, _)| {
            query.is_empty()
                || name.to_lowercase().contains(&query)
                || about.to_lowercase().contains(&query)
        });
        all
    }

    pub fn run(&mut self, action: Action) {
        self.palette = None;
        match action {
            Action::Command(name) => {
                let name = if name.starts_with('/') {
                    name
                } else {
                    format!("/{name}")
                };
                self.draft.set(&format!("{name} "));
            }
            Action::Theme => self.toggle_theme(),
            Action::Split => self.toggle_split(),
            Action::SideBySide => self.side_by_side = !self.side_by_side,
            Action::Rescan => self.rescan(),
            Action::Interrupt => {
                if let Some(handle) = self.tab().and_then(|tab| tab.handle.as_ref()) {
                    handle.interrupt();
                }
            }
            Action::Session(at) => self.active = at.min(self.tabs.len().saturating_sub(1)),
        }
    }

    pub fn palette_view(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let palette = self.palette.clone()?;
        let theme = self.theme;
        let rows = self.actions().into_iter().take(SHOWN).enumerate().map(
            |(at, (name, about, action))| {
                div()
                    .id(("action", at))
                    .flex()
                    .gap_3()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .when(at == palette.selected, |row| row.bg(theme.raised))
                    .child(div().font_family(MONO).text_color(theme.accent).child(name))
                    .child(div().flex_1().truncate().text_color(theme.dim).child(about))
                    .on_click(cx.listener(move |root, _, _, cx| {
                        root.run(action.clone());
                        cx.notify();
                    }))
            },
        );
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .justify_center()
                .pt(px(120.))
                .child(
                    div()
                        .w(px(620.))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_2()
                        .rounded_lg()
                        .shadow_lg()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.surface)
                        .child(
                            div()
                                .p_2()
                                .font_family(MONO)
                                .child(format!("❯ {}", palette.query)),
                        )
                        .children(rows),
                )
                .into_any_element(),
        )
    }
}
