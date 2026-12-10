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
            let devices = state
                .browsers
                .iter()
                .map(|linked| linked.info.device_id.clone())
                .collect();
            let outboxes: Vec<Sender<String>> = state
                .browsers
                .iter()
                .map(|linked| linked.outbox.clone())
                .collect();
            state.pairing.insert(id, Pairing { devices, picked });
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

    pub fn paired(&self, id: u64, device: &str, name: &str) {
        let mut state = self.state();
        let asked = state
            .pairing
            .get(&id)
            .is_some_and(|pairing| pairing.devices.iter().any(|known| known == device));
        if !asked {
            return;
        }
        if let Some(pairing) = state.pairing.remove(&id) {
            let _ = pairing.picked.send((device.to_string(), name.to_string()));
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
mod tests {
    use crate::hub::Hub;
    use crate::hub::tests::{info, sent};
    use crate::value::{text, whole};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    #[test]
    fn pairing_picks_the_browser_that_connects_and_renames_it() {
        let hub = Hub::default();
        let (outbox, inbox) = channel();
        hub.link(info("a"), outbox);
        let answering = hub.clone();
        let worker = std::thread::spawn(move || {
            let asked = sent(&inbox);
            assert_eq!(text(&asked, "type"), "pair");
            answering.paired(whole(&asked, "id").unwrap(), "a", "Work laptop");
            assert_eq!(text(&sent(&inbox), "type"), "pair_ended");
        });
        let paired = hub.pair("s", Duration::from_secs(5));
        worker.join().unwrap();
        assert_eq!(
            paired.map(|browser| browser.name),
            Ok("Work laptop".to_string())
        );
        assert_eq!(hub.chosen("s"), Some("a".to_string()));
    }
}
