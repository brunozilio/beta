use crate::trail::Trail;
use builtin::background::Launcher;
use local::shell::Grant;
use sdk::ports::Shell;
use std::env;
use std::sync::Arc;
use words::tr;

pub const AGENT_RUN: &str = "agent-run";

pub struct Detacher {
    pub program: String,
    pub home: String,
    pub root: String,
    pub environment: Vec<(String, String)>,
    pub grant: Grant,
    pub trail: Arc<Trail>,
}

pub fn inherited() -> Vec<(String, String)> {
    let own = [
        remote::process::held(),
        remote::process::ticket(),
        remote::process::resume(),
        remote::process::prompt(),
        remote::process::by(),
        remote::process::within(),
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

impl Detacher {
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

impl Launcher for Detacher {
    fn agent(&self, shell: &dyn Shell, task: &str) -> Result<String, String> {
        let pairs: Vec<(&str, &str)> = self
            .environment
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let (named, by) = (remote::process::by(), self.trail.by().value().to_json());
        let mut pairs = pairs;
        pairs.push((&named, &by));
        let command = self.command(task)?;
        self.grant.allow(&command);
        shell.start_with(&command, &self.root, &pairs)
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
