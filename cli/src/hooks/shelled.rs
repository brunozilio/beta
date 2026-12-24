use crate::prompts::SHELL_RAN;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const EVENTS: [&str; 2] = ["SessionStart", "UserPromptSubmit"];
const RAN_CHARS: usize = 30_000;

#[derive(Clone, Default)]
pub struct Shelled {
    ran: Arc<Mutex<Vec<String>>>,
}

struct Telling {
    event: &'static str,
    shelled: Shelled,
}

impl Shelled {
    fn ran(&self) -> MutexGuard<'_, Vec<String>> {
        self.ran.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn hooks(&self) -> Vec<Box<dyn Hook>> {
        let hook = |event| {
            Box::new(Telling {
                event,
                shelled: self.clone(),
            }) as Box<dyn Hook>
        };
        EVENTS.into_iter().map(hook).collect()
    }

    pub fn record(&self, command: &str, shown: &str) {
        let shown = sdk::cut(
            shown,
            RAN_CHARS,
            "run it again filtered with grep, head or tail",
        );
        self.ran().push(format!(
            "{SHELL_RAN}\n<bash-input>{command}</bash-input>\n<bash-output>{shown}</bash-output>"
        ));
    }

    pub fn untold(&self) -> Vec<String> {
        self.ran().clone()
    }
}

impl Hook for Telling {
    fn name(&self) -> &str {
        "shelled"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let mut ran = self.shelled.ran();
        match event {
            Event::SessionStart { resumed: false } => ran.clear(),
            Event::UserPromptSubmit { .. } if !ran.is_empty() => {
                let told = std::mem::take(&mut *ran);
                return Ok(HookResult::context(told.join("\n\n")));
            }
            _ => {}
        }
        Ok(HookResult::default())
    }
}

#[cfg(test)]
mod tests;
