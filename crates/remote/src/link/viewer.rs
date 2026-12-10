use std::io::{BufRead, BufReader, Write};
use std::net::{Shutdown, TcpStream};
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use json::Value;

use super::client::dial;
use crate::value::{kind, number, object, string, text};

const START_WAIT: Duration = Duration::from_secs(20);
const LIST_WAIT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub title: String,
    pub workspace: String,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    Screen(String),
    Closed,
    Problem(String),
    Quiet,
}

pub struct Viewer {
    socket: TcpStream,
    inbox: Receiver<Value>,
    open: String,
}

fn listed(value: &Value) -> Vec<Listed> {
    let sessions = value.get("sessions").and_then(Value::as_array);
    let each = |session: &Value| Listed {
        id: text(session, "id").to_string(),
        title: text(session, "title").to_string(),
        workspace: text(session, "workspace").to_string(),
        state: text(session, "state").to_string(),
    };
    sessions.unwrap_or_default().iter().map(each).collect()
}

impl Viewer {
    pub fn connect(home: &Path) -> Result<Viewer, String> {
        let (socket, key) = dial(home)?;
        let hello = object(vec![("type", string("view")), ("key", string(key))]);
        let reading = socket
            .try_clone()
            .map_err(|e| format!("cannot keep the daemon link: {e}"))?;
        let (outbox, inbox) = channel();
        thread::spawn(move || {
            for line in BufReader::new(reading).lines().map_while(Result::ok) {
                let parsed = json::parse(&line).unwrap_or(Value::Null);
                if outbox.send(parsed).is_err() {
                    return;
                }
            }
        });
        let viewer = Viewer {
            socket,
            inbox,
            open: String::new(),
        };
        viewer.send(&hello)?;
        Ok(viewer)
    }

    fn send(&self, value: &Value) -> Result<(), String> {
        let mut writer = &self.socket;
        writeln!(writer, "{}", value.to_json())
            .map_err(|e| format!("the daemon closed the connection: {e}"))
    }

    fn wait(&self, wanted: &str, within: Duration) -> Result<Value, String> {
        let start = Instant::now();
        loop {
            let left = within.saturating_sub(start.elapsed());
            let value = match self.inbox.recv_timeout(left) {
                Ok(value) => value,
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!("the daemon did not answer within {within:?}"));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("the daemon closed the connection".to_string());
                }
            };
            match kind(&value) {
                found if found == wanted => return Ok(value),
                "error" => return Err(text(&value, "text").to_string()),
                _ => {}
            }
        }
    }

    pub fn sessions(&self) -> Result<Vec<Listed>, String> {
        Ok(listed(&self.wait("sessions", LIST_WAIT)?))
    }

    pub fn reopen(&self, workspace: &str, session: &str) -> Result<String, String> {
        self.send(&object(vec![
            ("type", string("start")),
            ("workspace", string(workspace)),
            ("resume", string(session)),
        ]))?;
        let started = self.wait("started", START_WAIT)?;
        Ok(text(&started, "session").to_string())
    }

    pub fn open(&mut self, session: &str, (columns, rows): (usize, usize)) -> Result<(), String> {
        self.open = session.to_string();
        self.send(&object(vec![
            ("type", string("open")),
            ("session", string(session)),
            ("columns", number(columns as u64)),
            ("rows", number(rows as u64)),
        ]))
    }

    pub fn size(&self, (columns, rows): (usize, usize)) -> Result<(), String> {
        self.send(&object(vec![
            ("type", string("size")),
            ("columns", number(columns as u64)),
            ("rows", number(rows as u64)),
        ]))
    }

    pub fn keys(&self, data: &str) -> Result<(), String> {
        self.send(&object(vec![
            ("type", string("keys")),
            ("data", string(data)),
        ]))
    }

    pub fn next(&self, within: Duration) -> Seen {
        let value = match self.inbox.recv_timeout(within) {
            Ok(value) => value,
            Err(RecvTimeoutError::Timeout) => return Seen::Quiet,
            Err(RecvTimeoutError::Disconnected) => return Seen::Closed,
        };
        let ours = text(&value, "session") == self.open;
        match kind(&value) {
            "screen" if ours => Seen::Screen(text(&value, "data").to_string()),
            "closed" if ours => Seen::Closed,
            "error" => Seen::Problem(text(&value, "text").to_string()),
            _ => Seen::Quiet,
        }
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        let _ = self.socket.shutdown(Shutdown::Both);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listing_reads_each_session_and_its_state() {
        let value = json::parse(
            r#"{"type":"sessions","sessions":[{"id":"s1","title":"API errors","workspace":"/w","state":"waiting"}]}"#,
        )
        .unwrap();
        assert_eq!(
            listed(&value),
            vec![Listed {
                id: "s1".into(),
                title: "API errors".into(),
                workspace: "/w".into(),
                state: "waiting".into(),
            }]
        );
        assert!(listed(&Value::Null).is_empty());
    }
}
