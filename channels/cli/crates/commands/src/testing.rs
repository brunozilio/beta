use crate::Host;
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
            core: harness::Host {
                config: None,
                front: &self.screen,
                http: &self.bench,
                clock: &self.bench,
                random: &self.bench,
                tracer: None,
                platform: Platform {
                    os: "macos".to_string(),
                    arch: "aarch64".to_string(),
                },
                root: "/work".to_string(),
                lent: harness::Lent {
                    files: &self.disk,
                    shell: &self.disk,
                    vault: &self.shelf,
                    browser: &self.bench,
                    callback: &self.bench,
                },
            },
            env: &self.disk,
            home: "/home".to_string(),
        }
    }
}
