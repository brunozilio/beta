use crate::prompts::LANGUAGE;
use json::Value;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult, Update};
use std::sync::{Arc, Mutex, PoisonError};

pub const LANGUAGE_KEY: &str = "language";
pub const DEFAULT_LANGUAGE: &str = "default";
const LANGUAGE_CHARS: usize = 40;
const EVENTS: [&str; 2] = ["SettingsSaved", "SystemPrompt"];

pub fn chosen(section: Option<&Value>) -> &str {
    match section.and_then(Value::as_str).unwrap_or_default() {
        "" => DEFAULT_LANGUAGE,
        chosen => chosen,
    }
}

pub fn checked(language: &str) -> Result<Option<Value>, String> {
    let language = language.trim();
    let letters = language
        .chars()
        .all(|c| c.is_alphabetic() || c == ' ' || c == '-');
    if !letters || language.chars().count() > LANGUAGE_CHARS {
        return Err(format!(
            "`{language}` is not a language name; give one in up to {LANGUAGE_CHARS} letters, such as Portuguese, or {DEFAULT_LANGUAGE}"
        ));
    }
    let kept = match language.eq_ignore_ascii_case(DEFAULT_LANGUAGE) {
        true => "",
        false => language,
    };
    Ok(Some(Value::String(kept.to_string())))
}

struct Language {
    event: &'static str,
    chosen: Arc<Mutex<String>>,
}

pub fn hooks() -> Vec<Box<dyn Hook>> {
    let chosen = Arc::new(Mutex::new(String::new()));
    let hook = |event| {
        Box::new(Language {
            event,
            chosen: Arc::clone(&chosen),
        }) as Box<dyn Hook>
    };
    EVENTS.into_iter().map(hook).collect()
}

impl Hook for Language {
    fn name(&self) -> &str {
        "language"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let mut chosen = self.chosen.lock().unwrap_or_else(PoisonError::into_inner);
        match event {
            Event::SettingsSaved { config, .. } => {
                *chosen = match self::chosen(config.get(LANGUAGE_KEY)) {
                    DEFAULT_LANGUAGE => String::new(),
                    language => language.to_string(),
                };
            }
            Event::SystemPrompt { system, .. } if !chosen.is_empty() => {
                let told = format!("{system}\n\n{LANGUAGE} {chosen}.");
                return Ok(HookResult::update(Update::System(told)));
            }
            _ => {}
        }
        Ok(HookResult::default())
    }
}

#[cfg(test)]
mod tests;
