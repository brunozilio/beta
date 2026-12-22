use super::Sandbox;
use super::network::Network;
use std::sync::Arc;

const BOUND: &str = "type=bind,";
const ONLY_READ: &str = ",readonly";

pub(super) fn shut(mount: String) -> String {
    match mount.starts_with(BOUND) && !mount.ends_with(ONLY_READ) {
        true => format!("{mount}{ONLY_READ}"),
        false => mount,
    }
}

impl Sandbox {
    pub(crate) fn frozen(&self) -> Sandbox {
        let mut frozen = self.clone();
        frozen.frozen = true;
        frozen.settings.network = Network::Off;
        frozen.running = Arc::default();
        frozen
    }
}

#[cfg(test)]
mod tests;
