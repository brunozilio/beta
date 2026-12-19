use crate::prompts::{AGENTS_HEADING, SKILLS_HEADING};
use crate::styles::{self, KEY};
use sdk::hook::{Event, Hook, HookCtx, HookResult, Update};
use std::sync::{Arc, Mutex, PoisonError};

const EVENTS: [&str; 3] = ["SettingsSaved", "SystemPrompt", "UserPromptSubmit"];

struct System {
    event: &'static str,
    style: Arc<Mutex<String>>,
}

pub fn hooks() -> Vec<Box<dyn Hook>> {
    let style = Arc::new(Mutex::new(String::new()));
    let hook = |event| {
        Box::new(System {
            event,
            style: Arc::clone(&style),
        }) as Box<dyn Hook>
    };
    EVENTS.into_iter().map(hook).collect()
}

fn listing(title: &str, items: &[(&str, &str)]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = items
        .iter()
        .map(|(name, about)| format!("- {name}: {about}"))
        .collect();
    format!("\n\n{title}\n{}", lines.join("\n"))
}

pub fn built(system: &str, root: &str, style: &str, (agents, skills): Listed) -> String {
    let style = match style {
        "" => String::new(),
        style => format!("\n\n{style}"),
    };
    format!(
        "{system}\n\nThe workspace is {root}.{style}{}{}",
        listing(AGENTS_HEADING, agents),
        listing(SKILLS_HEADING, skills),
    )
}

type Listed<'a> = (&'a [(&'a str, &'a str)], &'a [(&'a str, &'a str)]);

impl System {
    fn style(&self) -> Option<Box<dyn styles::Style>> {
        let chosen = self.style.lock().unwrap_or_else(PoisonError::into_inner);
        styles::found(&chosen)
    }
}

impl Hook for System {
    fn name(&self) -> &str {
        "system_prompt"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let style = self.style();
        match event {
            Event::SettingsSaved { config, .. } => {
                let mut chosen = self.style.lock().unwrap_or_else(PoisonError::into_inner);
                *chosen = styles::chosen(config.get(KEY));
            }
            Event::SystemPrompt {
                system,
                agents,
                skills,
            } => {
                let style = style.filter(|_| ctx.main);
                let style = style.as_ref().map_or("", |style| style.instructions());
                let told = built(system, ctx.root, style, (agents, skills));
                return Ok(HookResult::update(Update::System(told)));
            }
            Event::UserPromptSubmit { .. } if ctx.main => {
                let reminder = style.as_ref().map_or("", |style| style.reminder());
                if !reminder.is_empty() {
                    return Ok(HookResult::context(reminder));
                }
            }
            _ => {}
        }
        Ok(HookResult::default())
    }
}

#[cfg(test)]
mod tests;
