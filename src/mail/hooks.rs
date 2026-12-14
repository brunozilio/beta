use super::Mail;
use sdk::Show;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult, Work};

const EVENTS: [&str; 6] = [
    "SessionStart",
    "UserPromptSubmit",
    "PostToolUse",
    "Idle",
    "TurnEnd",
    "SessionEnd",
];
const IDLE: &str = "is now idle, waiting for its person";
const EXITED: &str = "has exited";

struct Mailed {
    event: &'static str,
    home: String,
}

pub fn hooks(home: &str) -> Vec<Box<dyn Hook>> {
    let hook = |event| {
        Box::new(Mailed {
            event,
            home: home.to_string(),
        }) as Box<dyn Hook>
    };
    EVENTS.into_iter().map(hook).collect()
}

fn letter_name(ctx: &HookCtx) -> String {
    let now = ctx.tools.clock.now_ms().max(0);
    format!("{now:013}-{}", ctx.tools.random.token(6))
}

impl Mailed {
    fn mail<'c>(&'c self, ctx: &'c HookCtx) -> Mail<'c> {
        Mail {
            files: ctx.tools.files,
            home: &self.home,
        }
    }

    fn present(&self, ctx: &HookCtx) {
        let now = ctx.tools.clock.now_ms();
        let task = crate::hooks::reminders::task(ctx);
        let _ = self
            .mail(ctx)
            .present(ctx.session, ctx.root, now, task.as_deref());
    }

    fn letters(&self, ctx: &HookCtx) -> Vec<String> {
        let letters = self.mail(ctx).take(ctx.session);
        for letter in &letters {
            let note = format!("A message arrived from session {}", letter.from);
            ctx.tools.front.show(&Show::Note(&note));
        }
        letters.iter().map(|letter| letter.note()).collect()
    }

    fn told(&self, ctx: &HookCtx) -> HookResult {
        let letters = self.letters(ctx);
        match letters.is_empty() {
            true => HookResult::default(),
            false => HookResult::context(letters.join("\n\n")),
        }
    }

    fn idle(&self, ctx: &HookCtx) -> HookResult {
        self.mail(ctx).idle(ctx.session, IDLE, &letter_name(ctx));
        HookResult {
            run: self.letters(ctx).into_iter().map(Work::Message).collect(),
            ..HookResult::default()
        }
    }

    fn ended(&self, ctx: &HookCtx) {
        let mail = self.mail(ctx);
        mail.idle(ctx.session, EXITED, &letter_name(ctx));
        match ctx.core.messages().is_empty() {
            true => mail.forget(ctx.session),
            false => mail.close(ctx.session, ctx.tools.clock.now_ms()),
        }
    }
}

impl Hook for Mailed {
    fn name(&self) -> &str {
        "mail"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        Ok(match event {
            Event::SessionStart { .. } | Event::TurnEnd { .. } => {
                self.present(ctx);
                HookResult::default()
            }
            Event::UserPromptSubmit { .. } => {
                self.present(ctx);
                self.told(ctx)
            }
            Event::PostToolUse { .. } => self.told(ctx),
            Event::Idle => self.idle(ctx),
            Event::SessionEnd => {
                self.ended(ctx);
                HookResult::default()
            }
            _ => HookResult::default(),
        })
    }
}

#[cfg(test)]
mod tests;
