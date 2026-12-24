use crate::board::{Allowance, Answer, Board, STUCK, answered};
use crate::links::Link;
use crate::oauth::RESOURCE;
use crate::site::{Site, object, refuse, reply};
use access::{Permission, Principal};
use httpd::{Request, Responder};
use json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

mod speaking;

use speaking::Spoken;

const AT_ONCE: usize = 8;
const LONGEST: usize = 1024 * 1024;
const JSON: &str = "application/json";
const BUSY: &str = "this connection already has 8 calls under way; wait for one to end";

#[derive(Clone, Default)]
pub struct Calls(Arc<Mutex<HashMap<String, usize>>>);

struct Turn(Calls, String);

pub(crate) fn bearer(request: &Request) -> Option<&str> {
    request.header("authorization")?.strip_prefix("Bearer ")
}

impl Calls {
    fn begin(&self, link: &str) -> Option<Turn> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let count = held.entry(link.to_string()).or_default();
        if *count >= AT_ONCE {
            return None;
        }
        *count += 1;
        Some(Turn(self.clone(), link.to_string()))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut held = self.0.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = held.get_mut(&self.1) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                held.remove(&self.1);
            }
        }
    }
}

struct Caller {
    board: Arc<dyn Board>,
    person: Principal,
    alone: bool,
    allowance: Allowance,
}

impl speaking::Tools for Caller {
    fn all(&self) -> Vec<Value> {
        self.board.tools(&self.person, self.alone, &self.allowance)
    }

    fn call(&self, name: &str, given: &Value) -> Result<Value, String> {
        let asked = (name, given);
        self.board
            .used(&self.person, self.alone, &self.allowance, asked)
    }
}

impl Site {
    fn unsigned(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        let base = self.origin(request);
        let found = bearer(request).map_or("", |_| "error=\"invalid_token\", ");
        let asks = format!(
            "Bearer {found}resource_metadata=\"{base}/.well-known/oauth-protected-resource{RESOURCE}\""
        );
        let told = object(vec![("error", Value::String("connect first".to_string()))]);
        reply(responder, 401, &[("WWW-Authenticate", &asks)], &told)
    }

    fn caller(&self, request: &Request, (person, link): (Principal, &Link)) -> Option<Caller> {
        Some(Caller {
            board: self.board.clone()?,
            alone: self.private && !person.may(Permission::Manage),
            person,
            allowance: Allowance {
                scopes: link.scopes.clone(),
                squad: link.squad.clone(),
                address: self.origin(request),
                client: link.name.clone(),
            },
        })
    }

    pub(crate) fn mcp(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        if request.header("origin").is_some() && !self.ours(request) {
            return refuse(responder, 403, "this page may not call this server");
        }
        let linked = bearer(request).and_then(|token| self.door.linked(token));
        let linked = linked.filter(|(_, link)| link.calls());
        let Some((person, link)) = linked else {
            return self.unsigned(request, responder);
        };
        if request.method != "POST" {
            return refuse(responder, 405, "send each message with POST");
        }
        if request.body.len() > LONGEST {
            return refuse(responder, 413, "that message is over 1 MB");
        }
        let Some(caller) = self.caller(request, (person, &link)) else {
            return refuse(responder, 503, "the board is not open; try again soon");
        };
        let Some(turn) = self.calls.begin(&link.id) else {
            let told = object(vec![("error", Value::String(BUSY.to_string()))]);
            return reply(responder, 429, &[("Retry-After", "2")], &told);
        };
        let spoken = match Spoken::read(request) {
            Ok(spoken) => spoken,
            Err((status, told)) => return reply(responder, status, &[], &told),
        };
        let socket = responder.take()?;
        let _ = socket.set_write_timeout(Some(STUCK));
        thread::spawn(move || {
            let _turn = turn;
            let (status, body) = match spoken.answer(&caller) {
                Some((status, told)) => (status, told.to_json().into_bytes()),
                None => (202, Vec::new()),
            };
            answered(
                socket,
                &Answer {
                    status,
                    kind: JSON,
                    body,
                    lasting: false,
                },
            );
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
