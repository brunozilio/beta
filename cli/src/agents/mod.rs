macro_rules! reading_bash {
    () => {
        "Use Bash only for commands that read: ls, git status, log, diff, show and blame, find, cat, head and tail, gh that reads, and the like. Never create, change, move or delete a file with it, never redirect output into a file, never install anything, commit, push or run something that changes the state of the machine or a service."
    };
}

pub mod choices;
mod explore;
mod fork;
mod general_purpose;
mod main;
mod searching;

use sdk::Agent;

pub fn all() -> Vec<Box<dyn Agent>> {
    vec![
        Box::new(main::Main),
        Box::new(explore::Explore),
        Box::new(general_purpose::GeneralPurpose),
        Box::new(fork::Fork),
    ]
}

#[cfg(test)]
mod tests;
