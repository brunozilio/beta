use super::{AGENT_TOOL, Halted, Screen, lock};
use json::Value;
use sdk::Show;
use std::io::Write;
use std::sync::Arc;
use ui::live::End;
use ui::terminal::THINKING;
use ui::theme;

const REPORT_HINT: &str = "(click or ctrl+o to read the report)";

impl<W: Write> Screen<W> {
    pub fn halted(&self) -> Halted {
        Arc::clone(&self.halted)
    }

    fn release(&self, label: &str) -> bool {
        let mut halted = lock(&self.halted);
        let before = halted.len();
        halted.retain(|each| each != label);
        halted.len() != before
    }

    pub(super) fn agent(&self, event: &Show) -> Result<(), String> {
        match event {
            Show::AgentStart { agent, label, args } => self.agent_start(agent, label, args),
            Show::AgentStep {
                label,
                step,
                tokens,
            } => self.agent_step(label, step, *tokens),
            Show::AgentText { label, text } => {
                lock(&self.ui).agent_said(label, text);
                Ok(())
            }
            Show::AgentResult { label, ok, text } => {
                lock(&self.ui).agent_result(label, *ok, text);
                Ok(())
            }
            Show::AgentDone { label, ok, text } => self.agent_done(label, *ok, text),
            _ => Ok(()),
        }
    }

    fn agent_start(&self, agent: &str, label: &str, args: &Value) -> Result<(), String> {
        let mut term = lock(&self.ui);
        let theme = *term.theme();
        let columns = term.columns();
        self.release(label);
        let prompt = args.get("prompt").cloned().unwrap_or(Value::Null);
        term.agent_start(agent, label, prompt.as_str().unwrap_or_default())?;
        term.set_label(label)?;
        let shown = Value::Object(vec![
            ("description".to_string(), Value::String(label.to_string())),
            ("prompt".to_string(), prompt),
        ]);
        term.print_call(
            &agent_key(label),
            &theme::call_line(&theme, agent, &shown, columns),
        )
    }

    fn agent_step(&self, label: &str, step: &str, tokens: u64) -> Result<(), String> {
        let mut term = lock(&self.ui);
        term.agent_step(label, step)?;
        term.agent_tokens(label, tokens);
        Ok(())
    }

    fn agent_done(&self, label: &str, ok: bool, text: &str) -> Result<(), String> {
        let mut term = lock(&self.ui);
        let theme = *term.theme();
        let mut full = theme::result_full(&theme, text, !ok);
        let end = match (self.release(label), ok) {
            (true, _) => End::Stopped,
            (false, true) => End::Done,
            (false, false) => End::Failed,
        };
        let short = match term.agent_done(label, end) {
            Some(done) => {
                full.insert(0, done.clone());
                vec![done, theme.dim(REPORT_HINT)]
            }
            None => theme::result_preview(&theme, text, !ok, term.columns()),
        };
        let (short, full) = (theme::branch(&theme, &short), theme::branch(&theme, &full));
        term.attach_result(&agent_key(label), &short, &full)?;
        term.set_label(THINKING)
    }
}

fn agent_key(label: &str) -> String {
    format!("{AGENT_TOOL}:{label}")
}
