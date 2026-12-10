use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use json::Value;

use crate::value::{number, object, set, string, text};

pub const CLOSE: &str = "\u{0}close";
pub const DISCONNECTED: &str = "The browser extension disconnected before it answered. Check that Chrome is still open, then call tabs_context_mcp and try again.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserInfo {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub version: String,
}

impl BrowserInfo {
    pub fn to_json(&self) -> Value {
        object(vec![
            ("deviceId", string(&self.device_id)),
            ("name", string(&self.name)),
            ("platform", string(&self.platform)),
            ("version", string(&self.version)),
        ])
    }

    pub fn from_json(value: &Value) -> Option<BrowserInfo> {
        let device_id = text(value, "deviceId").trim().to_string();
        let name = text(value, "name").trim();
        (!device_id.is_empty()).then(|| BrowserInfo {
            device_id,
            name: if name.is_empty() { "Chrome" } else { name }.to_string(),
            platform: text(value, "platform").trim().to_string(),
            version: text(value, "version").trim().to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    Browser(String),
    NoneConnected,
    Several(Vec<BrowserInfo>),
}

struct Linked {
    connection: u64,
    info: BrowserInfo,
    outbox: Sender<String>,
}

struct Pending {
    connection: u64,
    reply: Sender<Result<Value, String>>,
}

struct Pairing {
    devices: Vec<String>,
    picked: Sender<(String, String)>,
}

#[derive(Default)]
struct State {
    next: u64,
    browsers: Vec<Linked>,
    pending: HashMap<u64, Pending>,
    chosen: HashMap<String, String>,
    pairing: HashMap<u64, Pairing>,
    builds: Vec<String>,
}

#[derive(Clone, Default)]
pub struct Hub(Arc<Mutex<State>>);

pub fn no_browser() -> String {
    if crate::extension::paused() {
        return paused();
    }
    format!(
        "The browser extension is not connected. Ask the user to run /browser, load the extension it names in Chrome (chrome://extensions, Developer mode, Load unpacked) and keep Chrome open, then try again. Its icon shows no badge when it is connected to {}.",
        sys::brand::title()
    )
}

pub fn paused() -> String {
    format!(
        "{} is disconnected from the browser. Ask the user to run /browser and choose Reconnect.",
        sys::brand::title()
    )
}

impl Hub {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn link(&self, info: BrowserInfo, outbox: Sender<String>) -> u64 {
        let mut state = self.state();
        state.next += 1;
        let connection = state.next;
        let stale: Vec<u64> = state
            .browsers
            .iter()
            .filter(|linked| linked.info.device_id == info.device_id)
            .map(|linked| linked.connection)
            .collect();
        state
            .browsers
            .retain(|linked| linked.info.device_id != info.device_id);
        state.browsers.push(Linked {
            connection,
            info,
            outbox,
        });
        drop(state);
        for old in stale {
            self.fail_pending(old);
        }
        connection
    }

    pub fn drop_all(&self) {
        let gone = std::mem::take(&mut self.state().browsers);
        for linked in gone {
            let _ = linked.outbox.send(CLOSE.to_string());
            self.fail_pending(linked.connection);
        }
    }

    pub fn unlink(&self, connection: u64) {
        self.state()
            .browsers
            .retain(|linked| linked.connection != connection);
        self.fail_pending(connection);
    }

    fn fail_pending(&self, connection: u64) {
        let mut state = self.state();
        let gone: Vec<u64> = state
            .pending
            .iter()
            .filter(|(_, pending)| pending.connection == connection)
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            if let Some(pending) = state.pending.remove(&id) {
                let _ = pending.reply.send(Err(DISCONNECTED.to_string()));
            }
        }
    }

    pub fn expect(&self, build: &str) {
        let mut state = self.state();
        if !build.is_empty() && !state.builds.iter().any(|known| known == build) {
            state.builds.push(build.to_string());
        }
    }

    pub fn outdated(&self, build: &str) -> Option<String> {
        let state = self.state();
        if state.builds.iter().any(|known| known == build) {
            return None;
        }
        state.builds.first().cloned()
    }

    pub fn browsers(&self) -> Vec<BrowserInfo> {
        self.state()
            .browsers
            .iter()
            .map(|linked| linked.info.clone())
            .collect()
    }

    pub fn rename(&self, device: &str, name: &str) {
        let mut state = self.state();
        if let Some(linked) = state
            .browsers
            .iter_mut()
            .find(|linked| linked.info.device_id == device)
        {
            linked.info.name = name.to_string();
        }
    }

    pub fn choose(&self, session: &str, device: &str) -> bool {
        let mut state = self.state();
        let known = state
            .browsers
            .iter()
            .any(|linked| linked.info.device_id == device);
        if known {
            state.chosen.insert(session.to_string(), device.to_string());
        }
        known
    }

    pub fn chosen(&self, session: &str) -> Option<String> {
        let state = self.state();
        let device = state.chosen.get(session)?;
        state
            .browsers
            .iter()
            .any(|linked| &linked.info.device_id == device)
            .then(|| device.clone())
    }

    pub fn resolve(&self, session: &str) -> Resolved {
        if let Some(device) = self.chosen(session) {
            return Resolved::Browser(device);
        }
        let browsers = self.browsers();
        match browsers.as_slice() {
            [] => Resolved::NoneConnected,
            [only] => Resolved::Browser(only.device_id.clone()),
            _ => Resolved::Several(browsers),
        }
    }

    pub fn answer(&self, device: &str, id: u64, result: Result<Value, String>) {
        let mut state = self.state();
        let Some(asked) = state.pending.get(&id).map(|pending| pending.connection) else {
            return;
        };
        let same = state
            .browsers
            .iter()
            .any(|linked| linked.connection == asked && linked.info.device_id == device);
        if !same {
            return;
        }
        if let Some(pending) = state.pending.remove(&id) {
            let _ = pending.reply.send(result);
        }
    }

    pub fn call(&self, device: &str, message: Value, wait: Duration) -> Result<Value, String> {
        let (id, receiver) = self.send(device, message)?;
        let answer = receiver.recv_timeout(wait);
        self.state().pending.remove(&id);
        match answer {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Err(format!(
                "The browser did not answer within {} seconds. The page may be stuck or showing a dialog; take a screenshot to check.",
                wait.as_secs()
            )),
            Err(RecvTimeoutError::Disconnected) => Err(DISCONNECTED.to_string()),
        }
    }

    fn send(
        &self,
        device: &str,
        mut message: Value,
    ) -> Result<(u64, Receiver<Result<Value, String>>), String> {
        let mut state = self.state();
        let Some(linked) = state
            .browsers
            .iter()
            .find(|linked| linked.info.device_id == device)
        else {
            return Err(DISCONNECTED.to_string());
        };
        let (connection, outbox) = (linked.connection, linked.outbox.clone());
        state.next += 1;
        let id = state.next;
        let (reply, receiver) = channel();
        state.pending.insert(id, Pending { connection, reply });
        drop(state);
        set(&mut message, "id", number(id as f64));
        if outbox.send(message.to_json()).is_err() {
            self.state().pending.remove(&id);
            return Err(DISCONNECTED.to_string());
        }
        Ok((id, receiver))
    }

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
    use super::*;
    use crate::value::whole;

    fn info(device: &str) -> BrowserInfo {
        BrowserInfo {
            device_id: device.into(),
            name: format!("Chrome {device}"),
            platform: "mac".into(),
            version: "1".into(),
        }
    }

    fn sent(inbox: &std::sync::mpsc::Receiver<String>) -> Value {
        json::parse(&inbox.recv().unwrap()).unwrap()
    }

    #[test]
    fn one_browser_is_used_without_asking_and_several_need_a_choice() {
        let hub = Hub::default();
        assert_eq!(hub.resolve("s"), Resolved::NoneConnected);
        let (a, _ra) = channel();
        let first = hub.link(info("a"), a);
        assert_eq!(hub.resolve("s"), Resolved::Browser("a".into()));
        let (b, _rb) = channel();
        hub.link(info("b"), b);
        assert!(matches!(hub.resolve("s"), Resolved::Several(list) if list.len() == 2));
        assert!(hub.choose("s", "b"));
        assert_eq!(hub.resolve("s"), Resolved::Browser("b".into()));
        assert!(matches!(hub.resolve("other"), Resolved::Several(_)));
        hub.unlink(first);
        assert_eq!(hub.resolve("other"), Resolved::Browser("b".into()));
        assert!(!hub.choose("s", "gone"));
    }

    #[test]
    fn a_call_gets_the_answer_with_its_id_and_fails_when_the_browser_leaves() {
        let hub = Hub::default();
        let (outbox, inbox) = channel();
        let connection = hub.link(info("a"), outbox);
        let answering = hub.clone();
        let worker = std::thread::spawn(move || {
            let first = sent(&inbox);
            let id = whole(&first, "id").unwrap();
            answering.answer("b", id, Ok(string("intruder")));
            answering.answer("a", id, Ok(string(text(&first, "tool"))));
            let second = sent(&inbox);
            assert!(whole(&second, "id").is_some());
            answering.unlink(connection);
        });
        let call = || object(vec![("type", string("call")), ("tool", string("find"))]);
        let wait = Duration::from_secs(5);
        assert_eq!(hub.call("a", call(), wait), Ok(string("find")));
        assert_eq!(hub.call("a", call(), wait), Err(DISCONNECTED.to_string()));
        worker.join().unwrap();
    }

    #[test]
    fn a_reconnecting_browser_replaces_its_old_link_and_builds_are_checked() {
        let hub = Hub::default();
        let (a, _ra) = channel();
        hub.link(info("a"), a);
        let (again, _rb) = channel();
        hub.link(info("a"), again);
        assert_eq!(hub.browsers().len(), 1);
        assert_eq!(hub.outdated("old"), None);
        hub.expect("new");
        assert_eq!(hub.outdated("new"), None);
        assert_eq!(hub.outdated("old"), Some("new".to_string()));
    }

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

    #[test]
    fn dropping_all_browsers_closes_their_sockets_and_fails_their_calls() {
        let hub = Hub::default();
        let (outbox, inbox) = channel();
        hub.link(info("a"), outbox);
        let calling = hub.clone();
        let worker = std::thread::spawn(move || {
            let call = object(vec![("type", string("call"))]);
            calling.call("a", call, Duration::from_secs(5))
        });
        let _ = sent(&inbox);
        hub.drop_all();
        assert_eq!(worker.join().unwrap(), Err(DISCONNECTED.to_string()));
        assert_eq!(inbox.recv().unwrap(), CLOSE);
        assert!(hub.browsers().is_empty());
    }
}
