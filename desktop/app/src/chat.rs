use crate::root::Root;
use crate::theme::{MONO, Theme};
use crate::widgets::{code_block, markdown};
use desk::{Agent, Call, Item};
use gpui::{AnyElement, Context, Div, Stateful, div, prelude::*, px};

const OPEN_LINES: usize = 40;
const LIVE_LINES: usize = 15;

impl Root {
    pub fn chat(&mut self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let active = index;
        let mut rows: Vec<AnyElement> = Vec::new();
        if let Some(tab) = self.tabs.get(index) {
            for (at, item) in tab.transcript.items.iter().enumerate() {
                let open = self.open.contains(&(active, at));
                rows.push(row(item, open, &theme, (active, at), cx));
            }
            if tab.transcript.busy {
                let running = tab
                    .transcript
                    .running
                    .clone()
                    .unwrap_or_else(|| "Pensando…".to_string());
                // A command's output so far (! or Bash) arrives whole; its tail is shown live.
                let lines: Vec<&str> = running.lines().collect();
                let (title, tail) = match lines.len() {
                    0 | 1 => (running.clone(), Vec::new()),
                    count => (
                        "Executando…".to_string(),
                        lines[count.saturating_sub(LIVE_LINES)..].to_vec(),
                    ),
                };
                rows.push(
                    div()
                        .text_color(theme.accent)
                        .font_family(MONO)
                        .child(format!("✻ {title}"))
                        .into_any_element(),
                );
                if !tail.is_empty() {
                    rows.push(
                        div()
                            .pl(px(22.))
                            .child(code_block(&tail.join("\n"), &theme))
                            .into_any_element(),
                    );
                }
            }
            if let Some(ended) = &tab.ended {
                rows.push(
                    div()
                        .text_color(theme.red)
                        .child(ended.clone())
                        .into_any_element(),
                );
            }
        } else {
            rows.push(
                div()
                    .text_color(theme.dim)
                    .child("Abra um worktree na barra lateral para começar.")
                    .into_any_element(),
            );
        }
        div()
            .id(("chat", index))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(if index == self.active {
                &self.scroll
            } else {
                &self.chat_beside
            })
            .px_5()
            .py_4()
            .flex()
            .flex_col()
            .gap_3()
            .children(rows)
    }
}

fn bullet(color: gpui::Rgba) -> Div {
    div().w(px(14.)).flex_none().text_color(color).child("⏺")
}

fn row(
    item: &Item,
    open: bool,
    theme: &Theme,
    (tab, at): (usize, usize),
    cx: &mut Context<Root>,
) -> AnyElement {
    match item {
        Item::User(text) => div()
            .flex()
            .gap_2()
            .p_2()
            .rounded_md()
            .bg(theme.raised)
            .font_family(MONO)
            .child(div().text_color(theme.dim).child(">"))
            .child(div().flex_1().child(text.clone()))
            .into_any_element(),
        Item::Text(text) => div()
            .flex()
            .gap_2()
            .child(bullet(theme.text))
            .child(div().flex_1().min_w_0().child(markdown(text, theme)))
            .into_any_element(),
        Item::Thinking(text) => div()
            .flex()
            .gap_2()
            .text_color(theme.dim)
            .italic()
            .child(div().w(px(14.)).child("✻"))
            .child(div().flex_1().child(text.clone()))
            .into_any_element(),
        Item::Note(text) => div()
            .pl(px(22.))
            .text_sm()
            .text_color(theme.dim)
            .child(text.clone())
            .into_any_element(),
        Item::Call(call) => call_row(call, open, theme, (tab, at), cx),
        Item::Agent(agent) => agent_row(agent, theme),
    }
}

fn call_row(
    call: &Call,
    open: bool,
    theme: &Theme,
    (tab, at): (usize, usize),
    cx: &mut Context<Root>,
) -> AnyElement {
    let (color, mark) = match &call.outcome {
        None => (theme.accent, "…".to_string()),
        Some((true, _)) => (theme.green, "✓".to_string()),
        Some((false, _)) => (theme.red, "✗".to_string()),
    };
    let counted = call.preview.as_deref().map(counted).unwrap_or_default();
    let body = open.then(|| {
        let text = call
            .preview
            .clone()
            .or_else(|| call.outcome.as_ref().map(|outcome| outcome.1.clone()))
            .unwrap_or_default();
        let cut: Vec<&str> = text.lines().take(OPEN_LINES).collect();
        div().pl(px(22.)).child(code_block(&cut.join("\n"), theme))
    });
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .id(("call", tab * 100_000 + at))
                .flex()
                .gap_2()
                .cursor_pointer()
                .font_family(MONO)
                .child(bullet(color))
                .child(div().flex_1().truncate().child(call.summary.clone()))
                .child(div().text_color(theme.green).child(counted))
                .child(div().text_color(color).child(mark))
                .child(
                    div()
                        .text_color(theme.dim)
                        .child(if open { "▾" } else { "▸" }),
                )
                .on_click(cx.listener(move |root, _, _, cx| {
                    let key = (tab, at);
                    if !root.open.remove(&key) {
                        root.open.insert(key);
                    }
                    cx.notify();
                })),
        )
        .children(body)
        .into_any_element()
}

fn agent_row(agent: &Agent, theme: &Theme) -> AnyElement {
    let state = match &agent.outcome {
        None => agent
            .steps
            .last()
            .cloned()
            .unwrap_or_else(|| "começando".to_string()),
        Some((ok, _)) => {
            if *ok {
                "pronto".to_string()
            } else {
                "falhou".to_string()
            }
        }
    };
    div()
        .flex()
        .gap_2()
        .font_family(MONO)
        .child(bullet(theme.cyan))
        .child(
            div()
                .text_color(theme.cyan)
                .child(format!("{}({})", agent.agent, agent.label)),
        )
        .child(
            div()
                .flex_1()
                .truncate()
                .text_color(theme.dim)
                .child(format!("⎿ {state}")),
        )
        .child(div().text_color(theme.dim).child(format!(
            "{} passos · {}k",
            agent.steps.len(),
            agent.tokens / 1000
        )))
        .into_any_element()
}

/// "+N −M" of a diff preview; empty when it is not a diff.
pub fn counted(preview: &str) -> String {
    let added = preview
        .lines()
        .filter(|line| line.starts_with('+') && !line.starts_with("+++"))
        .count();
    let removed = preview
        .lines()
        .filter(|line| line.starts_with('-') && !line.starts_with("---"))
        .count();
    match added + removed {
        0 => String::new(),
        _ => format!("+{added} −{removed}"),
    }
}
