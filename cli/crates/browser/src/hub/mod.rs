mod call;
mod pairing;

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};

use json::Value;

use crate::extension::from_the_web;
use crate::home::{self, Home};
use crate::value::{object, string, text};

pub const CLOSE: &str = "\u{0}close";
pub const DISCONNECTED: &str = "The browser extension disconnected before it answered. Check that Chrome is still open, then call tabs_context_mcp and try again.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserInfo {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub version: String,
    pub build: String,
}

impl BrowserInfo {
    pub fn to_json(&self) -> Value {
        object(vec![
            ("deviceId", string(&self.device_id)),
            ("name", string(&self.name)),
            ("platform", string(&self.platform)),
            ("version", string(&self.version)),
            ("build", string(&self.build)),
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
            build: text(value, "build").trim().to_string(),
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
    connections: Vec<u64>,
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
    let here = home::here();
    if here.as_ref().is_ok_and(Home::paused) {
        return paused();
    }
    if here.as_ref().is_ok_and(Home::on_the_web) {
        return format!(
            "The browser extension is not connected. Ask the user to open Settings, My account on the web page of {}, install the extension under Browser and keep Chrome open, then try again.",
            toolbox::brand::title()
        );
    }
    format!(
        "The browser extension is not connected. Ask the user to run /browser, load the extension it names in Chrome (chrome://extensions, Developer mode, Load unpacked) and keep Chrome open, then try again. Its icon shows no badge when it is connected to {}.",
        toolbox::brand::title()
    )
}

pub fn paused() -> String {
    if home::here().is_ok_and(|home| home.is_lent()) {
        return format!(
            "{} is disconnected from the browser. Ask the user to open Settings, My account on its web page and choose Reconnect under Browser.",
            toolbox::brand::title()
        );
    }
    format!(
        "{} is disconnected from the browser. Ask the user to run /browser and choose Reconnect.",
        toolbox::brand::title()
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

    pub fn device(&self, connection: u64) -> Option<String> {
        let state = self.state();
        let mut linked = state.browsers.iter();
        let found = linked.find(|linked| linked.connection == connection);
        found.map(|linked| linked.info.device_id.clone())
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
        if from_the_web(build) || state.builds.iter().any(|known| known == build) {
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
}

#[cfg(test)]
mod tests;
