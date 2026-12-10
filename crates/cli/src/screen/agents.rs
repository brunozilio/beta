use super::ops::Op;
use super::{AGENT_TOOL, Halted, Screen, Told, lock};
use json::Value;
use sdk::Show;
use std::io::Write;
use std::sync::Arc;
use ui::live::End;
use ui::terminal::{THINKING, Terminal};
use ui::theme;

const REPORT_HINT: &str = "(click or ctrl+o to read the report)";

impl<W: Write + Send + 'static> Screen<W> {
    pub fn halted(&self) -> Halted {
        Arc::clone(&self.halted)
    }

    pub fn told(&self) -> Told {
        Arc::clone(&self.told)
    }

    fn release(&self, id: &str) -> bool {
        let mut halted = lock(&self.halted);
        let before = halted.len();
        halted.retain(|each| each != id);
        halted.len() != before
    }

    pub(super) fn agent(&self, event: &Show) -> Option<Op> {
        Some(match event {
            Show::AgentStart {
                id,
                agent,
                label,
                args,
            } => {
                self.release(id);
                Op::AgentStart {
                    id: (*id).to_string(),
                    agent: (*agent).to_string(),
                    label: (*label).to_string(),
                    prompt: args.get("prompt").cloned().unwrap_or(Value::Null),
                }
            }
            Show::AgentStep {
                id, step, tokens, ..
            } => Op::AgentStep {
                id: (*id).to_string(),
                step: (*step).to_string(),
                tokens: *tokens,
            },
            Show::AgentText { id, text } => Op::AgentText {
                id: (*id).to_string(),
                text: (*text).to_string(),
            },
            Show::AgentResult { id, ok, text } => Op::AgentResult {
                id: (*id).to_string(),
                ok: *ok,
                text: (*text).to_string(),
            },
            Show::AgentDone { id, ok, text, .. } => Op::AgentDone {
                id: (*id).to_string(),
                ok: *ok,
                text: (*text).to_string(),
                end: match (self.release(id), *ok) {
                    (true, _) => End::Stopped,
                    (false, true) => End::Done,
                    (false, false) => End::Failed,
                },
            },
            _ => return None,
        })
    }
}

pub(super) fn apply<W: Write>(term: &mut Terminal<W>, op: &Op) -> Result<(), String> {
    match op {
        Op::AgentStart {
            id,
            agent,
            label,
            prompt,
        } => start(term, id, agent, label, prompt),
        Op::AgentStep { id, step, tokens } => {
            term.agent_step(id, step)?;
            term.agent_tokens(id, *tokens);
            if term.interactive() {
                return Ok(());
            }
            term.attach(&format!("  {}  {step}", theme::BRANCH))
        }
        Op::AgentText { id, text } => {
            term.agent_said(id, text);
            Ok(())
        }
        Op::AgentResult { id, ok, text } => {
            term.agent_result(id, *ok, text);
            Ok(())
        }
        Op::AgentDone { id, ok, text, end } => done(term, id, *ok, text, *end),
        _ => Ok(()),
    }
}

fn start<W: Write>(
    term: &mut Terminal<W>,
    id: &str,
    agent: &str,
    label: &str,
    prompt: &Value,
) -> Result<(), String> {
    let theme = *term.theme();
    let columns = term.columns();
    term.agent_start(id, agent, label, prompt.as_str().unwrap_or_default())?;
    term.set_label(label)?;
    let shown = Value::Object(vec![
        ("description".to_string(), Value::String(label.to_string())),
        ("prompt".to_string(), prompt.clone()),
    ]);
    term.print_call(
        &agent_key(id),
        &theme::call_line(&theme, agent, &shown, columns),
    )
}

fn done<W: Write>(
    term: &mut Terminal<W>,
    id: &str,
    ok: bool,
    text: &str,
    end: End,
) -> Result<(), String> {
    let theme = *term.theme();
    let mut full = theme::result_full(&theme, text, !ok);
    let short = match term.agent_done(id, end) {
        Some(done) => {
            full.insert(0, done.clone());
            vec![done, theme.dim(REPORT_HINT)]
        }
        None => theme::result_preview(&theme, text, !ok, term.columns()),
    };
    let (short, full) = (theme::branch(&theme, &short), theme::branch(&theme, &full));
    term.attach_result(&agent_key(id), &short, &full)?;
    term.set_label(THINKING)
}

fn agent_key(id: &str) -> String {
    format!("{AGENT_TOOL}:{id}")
}
