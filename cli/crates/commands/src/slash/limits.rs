use super::registry;
use crate::app::App;
use words::tr;

const FREE: [&str; 22] = [
    "advisor", "btw", "clear", "compact", "computer", "context", "exit", "insights", "learn",
    "metrics", "model", "plan", "provider", "recap", "rename", "skills", "status", "style",
    "suggest", "tools", "usage", "voice",
];

const ACCOUNTS: [&str; 2] = ["provider", "tools"];

pub fn fits(app: &App, name: &str) -> Result<(), String> {
    if app.visiting && ACCOUNTS.contains(&name) {
        return Err(tr!(
            "/{} changes the accounts of whoever opened this session; open one of your own",
            name
        ));
    }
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
