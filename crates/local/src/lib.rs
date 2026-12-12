pub mod browser;
pub mod callback;
pub mod clock;
mod curl;
pub mod environment;
pub mod files;
pub mod http;
mod jobs;
mod kept;
pub mod log;
mod no_proxy;
pub mod plugin;
mod process;
pub mod random;
pub mod shell;

use std::path::Path;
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

pub fn private_folder(folder: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let failed = |error: std::io::Error| {
        format!(
            "could not prepare the private folder {}: {error}; check its permissions",
            folder.display()
        )
    };
    std::fs::create_dir_all(folder).map_err(failed)?;
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700)).map_err(failed)
}

#[cfg(test)]
mod testing;

#[cfg(test)]
mod tests;
