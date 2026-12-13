use crate::root::{Root, Side};
use crate::theme::MONO;
use desk::Task;
use desk::git::Line;
use gpui::{AnyElement, Context, Div, Stateful, div, prelude::*, px};

const SIDES: [(Side, &str); 4] = [
    (Side::Diff, "Diff"),
    (Side::Tasks, "Tarefas"),
    (Side::Agents, "Agentes"),
    (Side::Usage, "Uso"),
];

impl Root {
    pub fn panel(&mut self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let tabs = SIDES.iter().enumerate().map(|(at, (side, name))| {
            let side = *side;
            div()
                .id(("side", at))
                .px_3()
                .py_1()
                .cursor_pointer()
                .border_b_2()
                .border_color(if side == self.side {
                    theme.accent
                } else {
                    theme.surface
                })
                .text_color(if side == self.side {
                    theme.text
                } else {
                    theme.dim
                })
                .child((*name).to_string())
                .on_click(cx.listener(move |root, _, _, cx| {
                    root.side = side;
                    cx.notify();
                }))
        });
        let tabs: Vec<_> = tabs.collect();
        let body = match self.side {
            Side::Diff => self.diff(cx),
            Side::Tasks => self.tasks(),
            Side::Agents => self.agents(),
            Side::Usage => self.usage(),
        };
        div()
            .w(px(if self.side == Side::Diff && self.side_by_side {
                820.
            } else {
                440.
            }))
            .flex_none()
            .flex()
            .flex_col()
            .bg(theme.surface)
            .child(
                div()
                    .flex()
                    .border_b_1()
                    .border_color(theme.border)
                    .children(tabs),
            )
            .child(body)
    }

    pub fn scrolled(&self, id: &'static str) -> Stateful<Div> {
        div()
            .id(id)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p_3()
            .flex()
            .flex_col()
            .gap_1()
    }

    fn diff(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let Some(tab) = self.tab() else {
            return div().into_any_element();
        };
        if tab.diff.is_empty() {
            return self
                .scrolled("diff")
                .text_color(theme.dim)
                .child("Nenhuma mudança no worktree.")
                .into_any_element();
        }
        let chosen = self.file.min(tab.diff.len() - 1);
        let files = tab.diff.iter().enumerate().map(|(at, file)| {
            div()
                .id(("file", at))
                .flex()
                .gap_2()
                .px_2()
                .rounded_md()
                .cursor_pointer()
                .font_family(MONO)
                .text_sm()
                .when(at == chosen, |row| row.bg(theme.raised))
                .child(div().flex_1().truncate().child(file.path.clone()))
                .child(
                    div()
                        .text_color(theme.green)
                        .child(format!("+{}", file.added)),
                )
                .child(
                    div()
                        .text_color(theme.red)
                        .child(format!("−{}", file.removed)),
                )
                .on_click(cx.listener(move |root, _, _, cx| {
                    root.file = at;
                    cx.notify();
                }))
        });
        if self.side_by_side {
            let rows = desk::git::side_by_side(&tab.diff[chosen].lines);
            let cell = |side: Option<(Line, String)>| {
                let cell = div()
                    .flex_1()
                    .min_w_0()
                    .px_2()
                    .font_family(MONO)
                    .text_xs()
                    .whitespace_nowrap()
                    .overflow_hidden();
                match side {
                    Some((Line::Added, text)) => {
                        cell.bg(theme.added).text_color(theme.green).child(text)
                    }
                    Some((Line::Removed, text)) => {
                        cell.bg(theme.removed).text_color(theme.red).child(text)
                    }
                    Some((Line::Hunk, text)) => cell.text_color(theme.cyan).pt_2().child(text),
                    Some((Line::Same, text)) => cell.text_color(theme.dim).child(text),
                    None => cell.bg(theme.raised),
                }
            };
            let rows: Vec<Div> = rows
                .into_iter()
                .map(|(left, right)| {
                    div()
                        .flex()
                        .child(cell(left))
                        .child(div().w(px(1.)).bg(theme.border))
                        .child(cell(right))
                })
                .collect();
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("files")
                        .max_h(px(180.))
                        .overflow_y_scroll()
                        .p_2()
                        .border_b_1()
                        .border_color(theme.border)
                        .children(files),
                )
                .child(self.scrolled("diff").children(rows))
                .into_any_element();
        }
        let lines = tab.diff[chosen].lines.iter().map(|(kind, line)| {
            let row = div()
                .px_2()
                .font_family(MONO)
                .text_xs()
                .whitespace_nowrap()
                .child(line.clone());
            match kind {
                Line::Added => row.bg(theme.added).text_color(theme.green),
                Line::Removed => row.bg(theme.removed).text_color(theme.red),
                Line::Hunk => row.text_color(theme.cyan).pt_2(),
                Line::Same => row.text_color(theme.dim),
            }
        });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("files")
                    .max_h(px(180.))
                    .overflow_y_scroll()
                    .p_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .children(files),
            )
            .child(self.scrolled("diff").overflow_x_scroll().children(lines))
            .into_any_element()
    }

    fn tasks(&self) -> AnyElement {
        let theme = self.theme;
        let tasks = self
            .tab()
            .map(|tab| tab.transcript.tasks.clone())
            .unwrap_or_default();
        if tasks.is_empty() {
            return self
                .scrolled("tasks")
                .text_color(theme.dim)
                .child("O agente ainda não montou uma lista de tarefas.")
                .into_any_element();
        }
        let rows = tasks.into_iter().map(|(name, state)| {
            let (mark, color) = match state {
                Task::Finished => ("☒", theme.green),
                Task::Running => ("◼", theme.accent),
                Task::Pending => ("☐", theme.dim),
            };
            div()
                .flex()
                .gap_2()
                .child(div().text_color(color).child(mark))
                .child(div().flex_1().child(name))
        });
        self.scrolled("tasks").children(rows).into_any_element()
    }

    fn agents(&self) -> AnyElement {
        let theme = self.theme;
        let Some(tab) = self.tab() else {
            return div().into_any_element();
        };
        let rows: Vec<Div> = tab
            .transcript
            .agents()
            .map(|agent| {
                let color = match &agent.outcome {
                    None => theme.accent,
                    Some((true, _)) => theme.green,
                    Some((false, _)) => theme.red,
                };
                let steps = agent.steps.iter().rev().take(5).map(|step| {
                    div()
                        .pl_3()
                        .text_xs()
                        .text_color(theme.dim)
                        .truncate()
                        .child(format!("⎿ {step}"))
                });
                div()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(div().text_color(color).child("⏺"))
                            .child(format!("{} · {}", agent.agent, agent.label)),
                    )
                    .children(steps)
            })
            .collect();
        match rows.is_empty() {
            true => self
                .scrolled("agents")
                .text_color(theme.dim)
                .child("Nenhum subagente nesta sessão.")
                .into_any_element(),
            false => self.scrolled("agents").children(rows).into_any_element(),
        }
    }
}
