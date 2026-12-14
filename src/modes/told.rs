use super::{Current, all};
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};
use std::sync::{Arc, Mutex, PoisonError};

const NOTE: &str = "From this message on, the permission mode is the one named here; what an earlier mode asked of you no longer applies. Mode:";
const DEFAULT: usize = 0;

#[derive(Clone)]
struct Told {
    current: Current,
    last: Arc<Mutex<Option<usize>>>,
}

impl Told {
    fn changed(&self) -> Option<String> {
        let at = self.current.at();
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if *last == Some(at) {
            return None;
        }
        *last = Some(at);
        let modes = all();
        let mode = modes.get(at)?;
        let note = format!("{NOTE} {}.", mode.name());
        Some(match mode.instructions() {
            "" => note,
            more => format!("{note}\n\n{more}"),
        })
    }

    fn begin(&self, resumed: bool) {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        *last = (!resumed).then_some(DEFAULT);
    }
}

struct On(&'static str, Told);

pub fn told(current: &Current) -> Vec<Box<dyn Hook>> {
    let told = Told {
        current: current.clone(),
        last: Arc::new(Mutex::new(Some(DEFAULT))),
    };
    ["SessionStart", "UserPromptSubmit", "PostToolUse"]
        .into_iter()
        .map(|event| Box::new(On(event, told.clone())) as Box<dyn Hook>)
        .collect()
}

impl Hook for On {
    fn name(&self) -> &str {
        "mode_told"
    }

    fn event(&self) -> &str {
        self.0
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::SessionStart { resumed } = event {
            self.1.current.always().clear();
            self.1.begin(*resumed);
            return Ok(HookResult::default());
        }
        Ok(self
            .1
            .changed()
            .map_or_else(HookResult::default, HookResult::context))
    }
}

#[cfg(test)]
mod tests;
