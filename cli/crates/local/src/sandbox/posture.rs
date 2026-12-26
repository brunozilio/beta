use super::Sandbox;
use super::network::Network;
use super::places::bound;
use std::fs;
use std::path::Path;
use std::sync::{Arc, PoisonError};
use toolbox::worktree::plain;

const BOUND: &str = "type=bind,";
const ONLY_READ: &str = ",readonly";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Posture {
    #[default]
    Open,
    Frozen,
    Draft,
}

pub(crate) struct Postures {
    pub(crate) open: Sandbox,
    pub(crate) frozen: Sandbox,
    pub(crate) draft: Sandbox,
}

pub(super) fn shut(mount: String) -> String {
    match mount.starts_with(BOUND) && !mount.ends_with(ONLY_READ) {
        true => format!("{mount}{ONLY_READ}"),
        false => mount,
    }
}

pub(super) fn written(root: &Path) -> Result<String, String> {
    let folder = toolbox::tasks::prototype(root);
    for each in [folder.parent().unwrap_or(root), &folder] {
        let _ = fs::create_dir(each);
        if !each.is_dir() || !plain(each) {
            return Err(format!(
                "the prototype cannot be written in {}, which is not a plain folder; remove what stands there",
                each.display()
            ));
        }
    }
    bound(&folder.to_string_lossy(), false)
}

impl Postures {
    pub(crate) fn of(open: Sandbox) -> Postures {
        Postures {
            frozen: open.held(Posture::Frozen),
            draft: open.held(Posture::Draft),
            open,
        }
    }

    pub(crate) fn marked(env: &[(&str, &str)]) -> Option<Posture> {
        let marks = [
            (toolbox::tasks::frozen(), Posture::Frozen),
            (toolbox::tasks::draft(), Posture::Draft),
        ];
        let named = |mark: &String| env.iter().any(|(name, _)| name == mark);
        let found = marks.into_iter().find(|(mark, _)| named(mark));
        found.map(|(_, posture)| posture)
    }

    pub(crate) fn at(&self, posture: Posture) -> &Sandbox {
        match posture {
            Posture::Open => &self.open,
            Posture::Frozen => &self.frozen,
            Posture::Draft => &self.draft,
        }
    }
}

impl Sandbox {
    pub(crate) fn held(&self, posture: Posture) -> Sandbox {
        let mut held = self.clone();
        held.posture = posture;
        held.running = Arc::default();
        match posture {
            Posture::Open => {}
            Posture::Frozen => held.settings.network = Network::Off,
            Posture::Draft => {
                held.settings.variables.clear();
                held.beside = Some(Arc::clone(&self.running));
            }
        }
        held
    }

    pub fn offline(&self) -> bool {
        self.settings.network == Network::Off
    }

    pub fn rest(&self) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        drop(running.take());
    }

    pub(super) fn brought(&self) -> &[String] {
        match self.posture {
            Posture::Draft => &[],
            _ => &self.settings.mounts,
        }
    }
}

#[cfg(test)]
mod tests;
