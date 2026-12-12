use sdk::ports::{Launcher, Shell};
use std::env;
use sys::tr;

pub const AGENT_RUN: &str = "agent-run";

pub struct Detacher<'a> {
    pub shell: &'a dyn Shell,
    pub program: String,
    pub home: String,
    pub root: String,
    pub environment: Vec<(String, String)>,
}

pub fn inherited() -> Vec<(String, String)> {
    let own = [
        remote::process::ticket(),
        remote::process::resume(),
        remote::process::prompt(),
        crate::watching::run(),
    ];
    env::vars()
        .filter(|(name, _)| !own.contains(name))
        .collect()
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn plain(task: &str) -> bool {
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    !task.is_empty() && task.chars().all(allowed)
}

impl Detacher<'_> {
    fn command(&self, task: &str) -> Result<String, String> {
        if !plain(task) {
            return Err(format!("`{task}` is not a background task name"));
        }
        Ok(format!(
            "{}={} exec {} {AGENT_RUN} {task}",
            remote::process::home_variable(),
            quoted(&self.home),
            quoted(&self.program)
        ))
    }
}

impl Launcher for Detacher<'_> {
    fn agent(&self, task: &str) -> Result<String, String> {
        let pairs: Vec<(&str, &str)> = self
            .environment
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        self.shell
            .start_with(&self.command(task)?, &self.root, &pairs)
    }
}

pub fn task(command: &str) -> Option<&str> {
    let (_, task) = command.rsplit_once(&format!(" {AGENT_RUN} "))?;
    Some(task)
}

pub fn shown(command: &str) -> Option<String> {
    task(command).map(|task| tr!("background agent {}", task))
}

#[cfg(test)]
mod tests;
