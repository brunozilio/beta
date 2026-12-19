use crate::prompts::WIDENED;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const EVENTS: [&str; 3] = ["FolderAdded", "SessionStart", "UserPromptSubmit"];

#[derive(Default)]
struct Folders {
    all: Vec<String>,
    untold: Vec<String>,
}

struct Widened {
    event: &'static str,
    folders: Arc<Mutex<Folders>>,
}

pub fn hooks() -> Vec<Box<dyn Hook>> {
    let folders = Arc::new(Mutex::new(Folders::default()));
    let hook = |event| {
        Box::new(Widened {
            event,
            folders: Arc::clone(&folders),
        }) as Box<dyn Hook>
    };
    EVENTS.into_iter().map(hook).collect()
}

pub fn told(folders: &[String]) -> String {
    let note = |folder: &String| format!("{WIDENED} {folder}");
    folders.iter().map(note).collect::<Vec<_>>().join("\n")
}

impl Widened {
    fn folders(&self) -> MutexGuard<'_, Folders> {
        self.folders.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Hook for Widened {
    fn name(&self) -> &str {
        "widened"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let mut folders = self.folders();
        match event {
            Event::FolderAdded { folder } => {
                folders.all.push(folder.to_string());
                folders.untold.push(folder.to_string());
            }
            Event::SessionStart { .. } => folders.untold = folders.all.clone(),
            Event::UserPromptSubmit { .. } if !folders.untold.is_empty() => {
                let untold = std::mem::take(&mut folders.untold);
                return Ok(HookResult::context(told(&untold)));
            }
            _ => {}
        }
        Ok(HookResult::default())
    }
}

#[cfg(test)]
mod tests;
