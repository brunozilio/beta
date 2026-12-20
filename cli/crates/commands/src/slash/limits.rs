use super::registry;
use crate::app::App;
use words::tr;

const FREE: [&str; 20] = [
    "advisor", "btw", "clear", "compact", "context", "exit", "insights", "learn", "metrics",
    "model", "plan", "provider", "recap", "rename", "skills", "status", "style", "suggest",
    "tools", "usage",
];

pub fn fits(app: &App, name: &str) -> Result<(), String> {
    match app.limited && reserved(name) {
        true => Err(tr!(
            "/{} changes the whole server; ask an administrator",
            name
        )),
        false => Ok(()),
    }
}

fn reserved(name: &str) -> bool {
    !FREE.contains(&name) && registry::all().iter().any(|each| each.name() == name)
}

#[cfg(test)]
mod tests;
