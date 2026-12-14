use harness::Host;
use sdk::Platform;
use testkit::{Bench, Memory, Screen, Shelf};

#[derive(Default)]
pub struct Machine {
    pub disk: Memory,
    pub screen: Screen,
    pub bench: Bench,
    pub shelf: Shelf,
}

impl Machine {
    pub fn host(&self) -> Host<'_> {
        Host {
            files: &self.disk,
            config: None,
            vault: &self.shelf,
            shell: &self.disk,
            front: &self.screen,
            http: &self.bench,
            clock: &self.bench,
            random: &self.bench,
            browser: &self.bench,
            callback: &self.bench,
            tracer: None,
            launcher: None,
            env: &self.disk,
            platform: Platform {
                os: "macos".to_string(),
                arch: "aarch64".to_string(),
            },
            root: "/work".to_string(),
            home: "/home".to_string(),
        }
    }
}
