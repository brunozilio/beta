use super::{Switch, on};
use crate::prompts::{ADVISOR_GUIDANCE, ADVISOR_OFF};
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};
use std::sync::Arc;
use std::sync::atomic::Ordering;

const EVENTS: [&str; 3] = ["SettingsSaved", "SessionStart", "UserPromptSubmit"];

struct Told {
    event: &'static str,
    switch: Arc<Switch>,
}

pub(super) fn hooks(switch: &Arc<Switch>) -> Vec<Box<dyn Hook>> {
    let told = |event| {
        Box::new(Told {
            event,
            switch: Arc::clone(switch),
        }) as Box<dyn Hook>
    };
    EVENTS.into_iter().map(told).collect()
}

impl Hook for Told {
    fn name(&self) -> &str {
        "advisor"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let switch = &self.switch;
        match event {
            Event::SettingsSaved { config, .. } => switch.on.store(on(config), Ordering::SeqCst),
            Event::SessionStart { .. } => switch.told.store(false, Ordering::SeqCst),
            Event::UserPromptSubmit { .. } => {
                let now = switch.on.load(Ordering::SeqCst);
                if switch.told.swap(now, Ordering::SeqCst) != now {
                    let note = if now { ADVISOR_GUIDANCE } else { ADVISOR_OFF };
                    return Ok(HookResult::context(note));
                }
            }
            _ => {}
        }
        Ok(HookResult::default())
    }
}
