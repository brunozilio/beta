pub mod browser;
pub mod callback;
pub mod clock;
mod curl;
pub mod files;
pub mod http;
pub mod installer;
pub mod process;
pub mod random;
pub mod shell;

use std::path::{Path, PathBuf};
use std::time::Duration;

const SIGN_IN_WAIT: Duration = Duration::from_secs(300);
const LOGS: &str = ".logs";
const INSTALLS: &str = "installed";

pub struct Machine {
    pub files: files::Files,
    pub shell: shell::Shell,
    pub http: http::Http,
    pub clock: clock::Clock,
    pub random: random::Random,
    pub browser: browser::Browser,
    pub callback: callback::Callback,
    pub process: process::Process,
    pub installer: installer::Installer,
}

impl Machine {
    pub fn new(data_folder: &Path) -> Self {
        Machine {
            files: files::Files,
            shell: shell::Shell,
            http: http::Http,
            clock: clock::Clock,
            random: random::Random,
            browser: browser::Browser,
            callback: callback::Callback::new(SIGN_IN_WAIT),
            process: process::Process::new(data_folder.join(LOGS)),
            installer: installer::Installer::new(PathBuf::from(data_folder).join(INSTALLS)),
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
mod tests {
    use super::*;
    use crate::testing::Folder;
    use sdk::ports;

    #[test]
    fn a_machine_offers_every_port_and_keeps_its_data_inside_the_data_folder() {
        let folder = Folder::new("machine");
        let machine = Machine::new(Path::new(&folder.text()));
        let _: &dyn ports::Files = &machine.files;
        let _: &dyn ports::Shell = &machine.shell;
        let _: &dyn ports::Http = &machine.http;
        let _: &dyn ports::Clock = &machine.clock;
        let _: &dyn ports::Random = &machine.random;
        let _: &dyn ports::Browser = &machine.browser;
        let _: &dyn ports::Callback = &machine.callback;
        let _: &dyn ports::Process = &machine.process;
        let _: &dyn ports::Installer = &machine.installer;
        let installed = ports::Installer::folder(&machine.installer);
        assert!(installed.starts_with(&folder.text()));
    }

    #[test]
    fn a_private_folder_is_created_for_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("private");
        let home = Path::new(&folder.text()).join("home");
        private_folder(&home).unwrap();
        let mode = std::fs::metadata(&home).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}
