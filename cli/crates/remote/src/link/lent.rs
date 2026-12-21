use super::Link;
use super::viewer::Viewer;
use crate::value::{number, object, string, text, whole};
use json::Value;

const LONGEST: usize = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub id: u64,
    pub method: String,
    pub path: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub id: u64,
    pub status: u16,
    pub data: String,
    pub done: bool,
}

impl Asked {
    pub(super) fn read(value: &Value) -> Option<Asked> {
        let (method, path) = (text(value, "method"), text(value, "path"));
        if !path.starts_with('/') || !matches!(method, "GET" | "POST") {
            return None;
        }
        Some(Asked {
            id: whole(value, "id")?,
            method: method.to_string(),
            path: path.to_string(),
            body: text(value, "body").to_string(),
        })
    }
}

impl Answer {
    pub(super) fn read(value: &Value) -> Option<Answer> {
        let data = text(value, "data");
        if data.len() > LONGEST {
            return None;
        }
        Some(Answer {
            id: whole(value, "id")?,
            status: u16::try_from(whole(value, "status")?).ok()?,
            data: data.to_string(),
            done: value.get("done") == Some(&Value::Bool(true)),
        })
    }
}

impl Link {
    pub fn ask_to(&self, phone: u64, asked: &Asked) {
        let body = vec![
            ("type", string("ask")),
            ("id", number(asked.id)),
            ("method", string(asked.method.as_str())),
            ("path", string(asked.path.as_str())),
            ("body", string(asked.body.as_str())),
        ];
        self.out(phone, object(body));
    }

    pub fn unask_to(&self, phone: u64, id: u64) {
        let body = vec![("type", string("unask")), ("id", number(id))];
        self.out(phone, object(body));
    }
}

impl Viewer {
    pub fn answer(&self, answer: &Answer) -> Result<(), String> {
        self.send(&object(vec![
            ("type", string("answer")),
            ("id", number(answer.id)),
            ("status", number(u64::from(answer.status))),
            ("data", string(answer.data.as_str())),
            ("done", Value::Bool(answer.done)),
        ]))
    }
}

#[cfg(test)]
mod tests;
