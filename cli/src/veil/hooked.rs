use super::Veil;
use super::outbound::{Outbound, ran};
use super::shown::{Held, hidden, revealed_input};
use sdk::hook::{Event, Hook, HookCtx, HookResult, Stream, Update};
use std::sync::Arc;

struct Noted(Arc<Veil>);

struct Hiding(Arc<Veil>);

struct Revealing {
    veil: Arc<Veil>,
    held: Held,
}

struct Switch(Arc<Veil>);

struct Forgetting(Arc<Veil>);

struct Passing(Arc<Veil>);

pub fn hooks(veil: Veil) -> Vec<Box<dyn Hook>> {
    let veil = Arc::new(veil);
    vec![
        Box::new(Switch(Arc::clone(&veil))),
        Box::new(Noted(Arc::clone(&veil))),
        Box::new(Hiding(Arc::clone(&veil))),
        Box::new(Revealing {
            veil: Arc::clone(&veil),
            held: Held::default(),
        }),
        Box::new(Outbound(Arc::clone(&veil))),
        Box::new(Passing(Arc::clone(&veil))),
        Box::new(Forgetting(veil)),
    ]
}

impl Hook for Noted {
    fn name(&self) -> &str {
        "veil"
    }

    fn event(&self) -> &str {
        "SystemPrompt"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let (Event::SystemPrompt { system, .. }, Some(note)) = (event, self.0.note()) else {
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
        let update = match kind {
            Stream::Text => {
                let shown = self.held.piece(&self.veil, ctx.thread, text, *last);
                shown.map(Update::Text)
            }
            Stream::ToolInput => revealed_input(&self.veil, text).map(Update::Text),
            Stream::Thinking => {
                let stream = format!("{}:thinking", ctx.thread);
                let shown = self.held.piece(&self.veil, &stream, text, *last);
                shown.map(Update::Shown)
            }
        };
        Ok(update.map_or_else(HookResult::default, HookResult::update))
    }
}

impl Hook for Switch {
    fn name(&self) -> &str {
        "veil"
    }

    fn event(&self) -> &str {
        "SettingsSaved"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::SettingsSaved { config, .. } = event {
            self.0.configure(config);
        }
        Ok(HookResult::default())
    }
}

impl Hook for Forgetting {
    fn name(&self) -> &str {
        "veil"
    }

    fn event(&self) -> &str {
        "SessionStart"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::SessionStart { resumed: false } = event {
            self.0.forget();
        }
        Ok(HookResult::default())
    }
}

impl Hook for Passing {
    fn name(&self) -> &str {
        "veil"
    }

    fn event(&self) -> &str {
        "PostToolUse"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::PostToolUse { past, .. } = event {
            ran(&self.0, past);
        }
        Ok(HookResult::default())
    }
}

#[cfg(test)]
mod tests;
