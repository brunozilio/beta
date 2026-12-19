use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use super::{BrowserInfo, DISCONNECTED, Hub, Pairing, no_browser};
use crate::value::{number, object, string};

impl Hub {
    pub fn pair(&self, session: &str, wait: Duration) -> Result<BrowserInfo, String> {
        let (picked, receiver) = channel();
        let (id, outboxes) = {
            let mut state = self.state();
            state.next += 1;
            let id = state.next;
            let connections = state
                .browsers
                .iter()
                .map(|linked| linked.connection)
                .collect();
            let outboxes: Vec<Sender<String>> = state
                .browsers
                .iter()
                .map(|linked| linked.outbox.clone())
                .collect();
            state.pairing.insert(
                id,
                Pairing {
                    connections,
                    picked,
                },
            );
            (id, outboxes)
        };
        if outboxes.is_empty() {
            self.state().pairing.remove(&id);
            return Err(no_browser());
        }
        tell_all(&outboxes, "pair", id);
        let answer = receiver.recv_timeout(wait);
        self.state().pairing.remove(&id);
        tell_all(&outboxes, "pair_ended", id);
        let (device, name) = answer.map_err(|_| {
            format!(
                "Nobody clicked 'Connect' in a browser within {} seconds. Ask the user which browser to use, or try switch_browser again.",
                wait.as_secs()
            )
        })?;
        if !name.trim().is_empty() {
            self.rename(&device, name.trim());
        }
        self.choose(session, &device);
        self.browsers()
            .into_iter()
            .find(|browser| browser.device_id == device)
            .ok_or_else(|| DISCONNECTED.to_string())
    }

    pub fn paired(&self, id: u64, connection: u64, name: &str) {
        let mut state = self.state();
        let asked = state
            .pairing
            .get(&id)
            .is_some_and(|pairing| pairing.connections.contains(&connection));
        let mut linked = state.browsers.iter();
        let device = linked
            .find(|linked| linked.connection == connection)
            .map(|linked| linked.info.device_id.clone());
        let (true, Some(device)) = (asked, device) else {
            return;
        };
        if let Some(pairing) = state.pairing.remove(&id) {
            let _ = pairing.picked.send((device, name.to_string()));
        }
    }
}

fn tell_all(outboxes: &[Sender<String>], kind: &str, id: u64) {
    let message = object(vec![("type", string(kind)), ("id", number(id as f64))]).to_json();
    for outbox in outboxes {
        let _ = outbox.send(message.clone());
    }
}

#[cfg(test)]
mod tests;
