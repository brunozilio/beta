use super::{Sandbox, Settings};
use std::fs;
use std::process::{Command, Stdio};

const KIND: &str = "bridge";
const BRIDGE: &str = "com.docker.network.bridge.name";
const APART: &str = "com.docker.network.bridge.enable_icc";
const LETTERS: usize = 12;
const NO_BLOCK: &str = "none";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Network {
    Own,
    Shared,
    Off,
}

#[derive(Clone)]
pub(super) struct Block {
    pub(super) unit: String,
    pub(super) mark: String,
}

impl Default for Block {
    fn default() -> Block {
        let guard = format!("{}-metadata-block", sys::brand::name());
        Block {
            unit: format!("/etc/systemd/system/{guard}.service"),
            mark: format!("/run/{guard}"),
        }
    }
}

pub fn name() -> String {
    format!("{}-sandbox", sys::brand::name())
}

pub fn bridge() -> String {
    let short: String = sys::brand::name().chars().take(LETTERS).collect();
    format!("sb-{short}")
}

impl Block {
    fn covers(&self) -> Result<(), String> {
        if fs::symlink_metadata(&self.unit).is_err() {
            return Ok(());
        }
        let mark = fs::read_to_string(&self.mark).unwrap_or_default();
        match mark.trim() {
            found if found == bridge() || found == NO_BLOCK => Ok(()),
            _ => Err(format!(
                "this server keeps the cloud's metadata service away only from Docker's default network; run `{} cloud update`",
                sys::brand::name()
            )),
        }
    }
}

fn asked(runtime: &str, arguments: &[&str]) -> Result<String, String> {
    let output = Command::new(runtime)
        .arg("network")
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{runtime} could not start ({error})"))?;
    match output.status.success() {
        true => Ok(String::from_utf8_lossy(&output.stdout).trim().to_string()),
        false => Err(super::places::cause(&String::from_utf8_lossy(
            &output.stderr,
        ))),
    }
}

fn kept(runtime: &str) -> Result<String, String> {
    let shown = format!(
        "{{{{.Driver}}}} {{{{index .Options \"{BRIDGE}\"}}}} {{{{index .Options \"{APART}\"}}}}"
    );
    asked(runtime, &["inspect", "--format", &shown, &name()])
}

fn ready(runtime: &str) -> Result<(), String> {
    let (name, bridge) = (name(), bridge());
    let wanted = format!("{KIND} {bridge} false");
    let mut found = kept(runtime);
    if found.is_err() {
        let (named, apart) = (format!("{BRIDGE}={bridge}"), format!("{APART}=false"));
        let made = ["create", "--driver", KIND, "--opt", &named, "--opt", &apart];
        let made = asked(runtime, &[&made[..], &[&name]].concat());
        found = kept(runtime).map_err(|gone| made.err().unwrap_or(gone));
    }
    match found? == wanted {
        true => Ok(()),
        false => Err(format!(
            "the Docker network {name} is not the one this program makes; remove it with `docker network rm {name}`"
        )),
    }
}

pub fn own(runtime: &str) -> Result<String, String> {
    ready(runtime).map(|()| name())
}

impl Settings {
    fn docker(&self) -> bool {
        !self.runtime.ends_with("podman")
    }
}

impl Sandbox {
    fn apart(&self) -> Result<(), String> {
        self.block.covers()?;
        ready(&self.settings.runtime)
    }

    pub fn settled(mut self) -> (Sandbox, Option<String>) {
        if self.settings.network != Network::Own || !self.settings.docker() {
            return (self, None);
        }
        let Err(why) = self.apart() else {
            return (self, None);
        };
        self.settings.network = Network::Shared;
        let told = format!(
            "the sandbox uses Docker's default network, where the containers of other sessions can reach it: {why}"
        );
        (self, Some(told))
    }

    pub(super) fn network(&self) -> Result<Option<String>, String> {
        match self.settings.network {
            Network::Off => Ok(Some("none".to_string())),
            Network::Own if self.settings.docker() => {
                self.apart()
                    .map_err(|why| format!("the sandbox has no network of its own: {why}"))?;
                Ok(Some(name()))
            }
            Network::Own | Network::Shared => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests;
