use super::Veil;
use super::shown::{Held, hidden, revealed_input};
use json::Value;
use sdk::hook::{Event, Hook, HookCtx, HookResult, Stream, Update};
use sdk::{Attempt, Guardrail, Past};
use std::sync::Arc;

struct Noted(Arc<Veil>);

struct Hiding(Arc<Veil>);

struct Revealing {
    veil: Arc<Veil>,
    held: Held,
}

struct Switch(Arc<Veil>);

pub fn hooks(veil: Veil) -> (Vec<Box<dyn Hook>>, Box<dyn Guardrail>) {
    let veil = Arc::new(veil);
    let hooks: Vec<Box<dyn Hook>> = vec![
        Box::new(Noted(Arc::clone(&veil))),
        Box::new(Hiding(Arc::clone(&veil))),
        Box::new(Revealing {
            veil: Arc::clone(&veil),
            held: Held::default(),
        }),
    ];
    (hooks, Box::new(Switch(veil)))
}

impl Hook for Noted {
    fn name(&self) -> &str {
        "veil"
    }

    fn event(&self) -> &str {
        "SystemPrompt"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let (Event::SystemPrompt { system }, Some(note)) = (event, self.0.note()) else {
            return Ok(HookResult::default());
        };
        Ok(HookResult::update(Update::System(format!(
            "{system}\n\n{note}"
        ))))
    }
}

impl Hook for Hiding {
    fn name(&self) -> &str {
        "veil"
    }

    fn event(&self) -> &str {
        "ModelRequest"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::ModelRequest { system, messages } = event else {
            return Ok(HookResult::default());
        };
        Ok(HookResult::update(Update::Request {
            system: Some(self.0.hide(system)),
            messages: Some(hidden(&self.0, messages)),
        }))
    }
}

impl Hook for Revealing {
    fn name(&self) -> &str {
        "veil"
    }

    fn event(&self) -> &str {
        "ModelStream"
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::ModelStream { kind, text, last } = event else {
            return Ok(HookResult::default());
        };
        let shown = match kind {
            Stream::Text => self.held.piece(&self.veil, ctx.thread, text, *last),
            Stream::ToolInput => revealed_input(&self.veil, text),
            Stream::Thinking => None,
        };
        Ok(shown.map_or_else(HookResult::default, |text| {
            HookResult::update(Update::Text(text))
        }))
    }
}

impl Guardrail for Switch {
    fn name(&self) -> &'static str {
        "veil"
    }

    fn check(&self, _attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        Ok(())
    }

    fn configure(&self, config: &Value) {
        self.0.configure(config);
    }
}

#[cfg(test)]
mod tests;
