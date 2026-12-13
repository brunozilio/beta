use super::plugins;
use plugin::gateway::Gateway;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

struct Held {
    gateways: Vec<Arc<dyn Gateway>>,
    seen: Vec<PathBuf>,
}

pub struct Gateways {
    home: String,
    held: Mutex<Held>,
}

impl Gateways {
    pub fn new(home: &str, gateways: Vec<Arc<dyn Gateway>>) -> Gateways {
        Gateways {
            home: home.to_string(),
            held: Mutex::new(Held {
                gateways,
                seen: plugins::installed(home),
            }),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn find(&self, name: &str) -> Option<Arc<dyn Gateway>> {
        let mut held = self.held();
        let known = |held: &Held| {
            let found = held.gateways.iter().find(|each| each.name() == name);
            found.map(Arc::clone)
        };
        if let Some(found) = known(&held) {
            return Some(found);
        }
        let installed = plugins::installed(&self.home);
        if installed == held.seen {
            return None;
        }
        held.seen = installed;
        for offered in plugins::added(Vec::new(), &self.home).gateways {
            let taken = held
                .gateways
                .iter()
                .any(|each| each.name() == offered.name());
            if !taken {
                held.gateways.push(offered);
            }
        }
        known(&held)
    }
}
