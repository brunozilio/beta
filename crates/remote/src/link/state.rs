use json::Value;

use super::{State, Status};
use crate::value::{number, object, string};

impl State {
    pub(super) fn send(&self, to: Option<u64>, body: Value) {
        let Some(outbox) = &self.outbox else {
            return;
        };
        let to = to.map_or(Value::Null, number);
        let line = object(vec![("type", string("out")), ("to", to), ("body", body)]);
        let _ = outbox.send(line.to_json());
    }

    pub(super) fn meta(&self) {
        let Some(outbox) = &self.outbox else {
            return;
        };
        let _ = outbox.send(meta(&self.status, self.busy).to_json());
    }

    pub(super) fn reachable(&self) -> bool {
        self.outbox.is_some() && (self.watchers > 0 || self.headless)
    }

    pub(super) fn hello(&self) -> Value {
        let status = &self.status;
        let pending = self.pending.iter().map(|(_, message)| message.clone());
        object(vec![
            ("type", string("hello")),
            ("name", string(folder_name(&status.workspace))),
            ("workspace", string(status.workspace.as_str())),
            ("title", string(status.title.as_str())),
            ("model", string(status.model.as_str())),
            ("mode", string(status.mode.as_str())),
            ("context", number(status.context)),
            ("busy", Value::Bool(self.busy)),
            ("items", Value::Array(self.history.clone())),
            ("pending", Value::Array(pending.collect())),
            ("menu", self.menu.clone().unwrap_or(Value::Null)),
        ])
    }
}

fn folder_name(path: &str) -> &str {
    path.rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or(path)
}

pub(super) fn meta(status: &Status, busy: bool) -> Value {
    object(vec![
        ("type", string("meta")),
        ("title", string(status.title.as_str())),
        ("workspace", string(status.workspace.as_str())),
        ("model", string(status.model.as_str())),
        ("busy", Value::Bool(busy)),
    ])
}

fn entries(list: &[(String, String)]) -> Value {
    let each = list.iter().map(|(name, description)| {
        object(vec![
            ("name", string(name.as_str())),
            ("description", string(description.as_str())),
        ])
    });
    Value::Array(each.collect())
}

pub(super) fn menu(
    commands: &[(String, String)],
    arguments: &[(String, Vec<(String, String)>)],
) -> Value {
    let arguments = arguments.iter().map(|(command, list)| {
        object(vec![
            ("command", string(command.as_str())),
            ("entries", entries(list)),
        ])
    });
    object(vec![
        ("commands", entries(commands)),
        ("arguments", Value::Array(arguments.collect())),
    ])
}
