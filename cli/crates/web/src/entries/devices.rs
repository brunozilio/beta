use super::{Entries, now};
use encoding::sha256::sha256_hex;

const NAMED: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Device {
    pub id: String,
    pub name: String,
    pub used: u64,
    pub here: bool,
}

impl Entries {
    pub fn on(&mut self, token: &str, device: &str) {
        let held = self.held.get_mut(&sha256_hex(token.as_bytes()));
        if let Some(entry) = held.filter(|entry| entry.device != device) {
            entry.device = device.to_string();
            self.keep();
        }
    }

    pub fn devices(&self, token: &str, id: &str) -> Vec<Device> {
        let own = sha256_hex(token.as_bytes());
        let now = now();
        let theirs = self
            .held
            .iter()
            .filter(|(_, each)| each.principal.id == id && each.link.is_none() && each.until > now);
        let mut found: Vec<Device> = theirs
            .map(|(key, each)| Device {
                id: key[..NAMED].to_string(),
                name: each.device.clone(),
                used: each.used(),
                here: *key == own,
            })
            .collect();
        found.sort_by(|a, b| (b.here, b.used, &b.id).cmp(&(a.here, a.used, &a.id)));
        found
    }

    pub fn end(&mut self, person: &str, device: &str) -> bool {
        let before = self.held.len();
        self.held.retain(|key, each| {
            let same = device.len() == NAMED && key.starts_with(device) && each.link.is_none();
            !(same && each.principal.id == person)
        });
        let ended = self.held.len() < before;
        if ended {
            self.keep();
        }
        ended
    }
}
