use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use json::Value;

use super::state::Agent;
use crate::files;
use crate::value::{number, object, string, text, whole};

const KEPT: usize = 30;
const FILE: &str = "ended.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Ended {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) workspace: String,
    pub(super) said: String,
    pub(super) outcome: String,
    pub(super) at: u64,
}

pub(in crate::daemon) fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

impl Ended {
    pub(super) fn of(agent: &Agent) -> Option<Ended> {
        let worth = !agent.title.is_empty() || !agent.said.is_empty();
        worth.then(|| Ended {
            id: agent.id.clone(),
            title: agent.title.clone(),
            workspace: agent.workspace.clone(),
            said: agent.said.clone(),
            outcome: agent.outcome.clone(),
            at: now(),
        })
    }

    pub(super) fn value(&self) -> Value {
        object(vec![
            ("id", string(self.id.as_str())),
            ("title", string(self.title.as_str())),
            ("workspace", string(self.workspace.as_str())),
            ("said", string(self.said.as_str())),
            ("outcome", string(self.outcome.as_str())),
            ("at", number(self.at)),
        ])
    }

    fn read(value: &Value) -> Option<Ended> {
        let id = text(value, "id");
        (!id.is_empty()).then(|| Ended {
            id: id.to_string(),
            title: text(value, "title").to_string(),
            workspace: text(value, "workspace").to_string(),
            said: text(value, "said").to_string(),
            outcome: text(value, "outcome").to_string(),
            at: whole(value, "at").unwrap_or(0),
        })
    }
}

pub(super) fn load(home: &Path) -> Vec<Ended> {
    let list = files::load(home, FILE);
    let list = list.as_array().unwrap_or_default();
    list.iter().filter_map(Ended::read).take(KEPT).collect()
}

pub(super) fn add(home: &Path, list: &mut Vec<Ended>, ended: Ended) {
    list.retain(|kept| kept.id != ended.id);
    list.insert(0, ended);
    list.truncate(KEPT);
    keep(home, list);
}

pub(super) fn remove(home: &Path, list: &mut Vec<Ended>, id: &str) -> bool {
    let before = list.len();
    list.retain(|kept| kept.id != id);
    let removed = list.len() != before;
    if removed {
        keep(home, list);
    }
    removed
}

fn keep(home: &Path, list: &[Ended]) {
    let value = Value::Array(list.iter().map(Ended::value).collect());
    files::save(home, FILE, &value);
}
