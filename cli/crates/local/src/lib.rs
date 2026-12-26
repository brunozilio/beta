pub mod beneath;
pub mod browser;
pub mod callback;
pub mod capture;
pub use machine::{clock, http, log, private_folder, random};
pub mod environment;
pub mod files;
pub mod gauges;
mod jobs;
mod kept;
pub mod plugin;
mod process;
pub mod sandbox;
pub mod shell;
mod started;
pub mod station;
pub mod timing;

use std::time::Duration;

const SIGN_IN_WAIT: Duration = Duration::from_secs(300);

pub struct Machine {
    pub files: files::Files,
    pub shell: shell::Shell,
    pub http: http::Http,
    pub clock: clock::Clock,
    pub random: random::Random,
    pub browser: browser::Browser,
    pub callback: callback::Callback,
    pub env: environment::Environment,
}

impl Machine {
    pub fn confined(mut self, sandbox: Option<sandbox::Sandbox>) -> Self {
        if let Some(sandbox) = sandbox {
            self.shell = self.shell.confined(sandbox);
        }
        self
    }

    pub fn new(environment: Vec<(String, String)>) -> Self {
        Machine {
            files: files::Files,
            shell: shell::Shell::new(environment),
            http: http::Http,
            clock: clock::Clock,
            random: random::Random,
            browser: browser::Browser,
            callback: callback::Callback::new(SIGN_IN_WAIT),
            env: environment::Environment,
        }
    }
}

#[cfg(test)]
mod testing;

#[cfg(test)]
mod tests;
