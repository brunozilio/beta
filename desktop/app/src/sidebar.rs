use crate::root::Root;
use desk::Pending;
use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px};

impl Root {
    pub fn sidebar(&mut self, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let mut rows: Vec<gpui::AnyElement> = Vec::new();
        rows.push(heading("REPOSITÓRIOS", theme.dim).into_any_element());
        for (at, repo) in self.repos.iter().enumerate() {
            let path = repo.path.clone();
            rows.push(
                div()
                    .id(("repo", at))
                    .pt_2()
                    .cursor_pointer()
                    .font_weight(FontWeight::SEMIBOLD)
                    .hover(|style| style.text_color(theme.accent))
                    .child(repo.name.clone())
                    .on_click(cx.listener(move |root, _, _, cx| {
                        root.open_folder(path.clone());
                        cx.notify();
                    }))
                    .into_any_element(),
            );
            for (place, worktree) in repo.worktrees.iter().enumerate() {
                let tab = self.tabs.iter().position(|tab| tab.root == worktree.path);
                let waiting = tab.map_or(0, |found| self.tabs[found].pending.len());
                let busy = tab.is_some_and(|found| self.tabs[found].transcript.busy);
                let active = tab == Some(self.active) && !self.tabs.is_empty();
                let path = worktree.path.clone();
                rows.push(
                    div()
                        .id(("worktree", at * 1000 + place))
                        .flex()
                        .items_center()
                        .gap_2()
                        .pl_3()
                        .py(px(3.))
                        .rounded_md()
                        .cursor_pointer()
                        .when(active, |row| row.bg(theme.raised))
                        .hover(|style| style.bg(theme.raised))
                        .child(
                            div()
                                .text_color(if busy { theme.accent } else { theme.dim })
                                .child("⎇"),
                        )
                        .child(div().flex_1().truncate().child(worktree.branch.clone()))
                        .children((waiting > 0).then(|| {
                            div()
                                .px_1()
                                .rounded_sm()
                                .bg(theme.yellow)
                                .text_color(theme.background)
                                .text_xs()
                                .child(format!("{waiting}"))
                        }))
                        .on_click(cx.listener(move |root, _, _, cx| {
                            root.open_folder(path.clone());
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }
        }
        rows.push(heading("APROVAÇÕES", theme.dim).pt_4().into_any_element());
        let mut none = true;
        for (at, tab) in self.tabs.iter().enumerate() {
            for pending in &tab.pending {
                none = false;
                rows.push(
                    div()
                        .id(("pending", rows.len()))
                        .pl_3()
                        .py(px(3.))
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.raised))
                        .child(div().text_color(theme.yellow).child(label(pending)))
                        .child(div().text_xs().text_color(theme.dim).child(tab.title()))
                        .on_click(cx.listener(move |root, _, _, cx| {
                            root.active = at;
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }
        }
        if none {
            rows.push(
                div()
                    .pl_3()
                    .text_color(theme.dim)
                    .text_sm()
                    .child("nada esperando você")
                    .into_any_element(),
            );
        }
        div()
            .id("sidebar")
            .w(px(250.))
            .flex_none()
            .flex()
            .flex_col()
            .p_3()
            .gap_1()
            .bg(theme.surface)
            .overflow_y_scroll()
            .children(rows)
    }
}

fn heading(text: &str, color: gpui::Rgba) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .child(text.to_string())
}

fn label(pending: &Pending) -> String {
    match pending {
        Pending::Approve { summary, .. } => format!("⏸ {summary}"),
        Pending::Ask { questions, .. } => format!(
            "? {}",
            questions
                .first()
                .map_or("", |question| question.header.as_str())
        ),
        Pending::Review { pages, .. } => format!("▤ revisar {} documento(s)", pages.len()),
        Pending::Sheet { tabs, .. } => {
            format!("▤ {}", tabs.first().map_or("tela", |tab| tab.0.as_str()))
        }
    }
}
