use crate::door::{Door, Grant};
use crate::entering::SLOW;
use crate::entries::{Entry, now};
use crate::site::{Site, entry, object, refuse, reply};
use access::Principal;
use encoding::sha256::sha256_hex;
use httpd::{Request, Responder};
use json::Value;
use std::thread;
use std::time::{Duration, Instant};

const LASTS: Duration = Duration::from_secs(90 * 24 * 3600);
const CODE_LASTS: Duration = Duration::from_secs(120);
const CHALLENGE: usize = 64;
const LONGEST: usize = 4_096;

pub(crate) fn bearer(request: &Request) -> Option<&str> {
    request.header("authorization")?.strip_prefix("Bearer ")
}

impl Door {
    pub(crate) fn grant(&self, token: &str, challenge: &str) -> Result<Option<String>, String> {
        if self.inside(token).is_none() {
            return Ok(None);
        }
        let Some(entry) = self.held().entries.get(token) else {
            return Ok(None);
        };
        let until = match entry.mark {
            Some(_) => now() + LASTS.as_secs(),
            None => entry.until,
        };
        self.promised(Grant {
            entry: Entry::ending(entry.principal, entry.mark, until),
            challenge: challenge.to_string(),
            until: Instant::now() + CODE_LASTS,
        })
        .map(Some)
    }

    pub(crate) fn taken(
        &self,
        code: &str,
        verifier: &str,
    ) -> Result<Option<(String, Principal)>, String> {
        let mut held = self.held();
        let found = held.grants.remove(code);
        let proven = |grant: &Grant| {
            grant.until > Instant::now() && grant.challenge == sha256_hex(verifier.as_bytes())
        };
        let Some(grant) = found.filter(proven) else {
            return Ok(None);
        };
        let person = grant.entry.principal.clone();
        let token = held.entries.put(grant.entry)?;
        Ok(Some((token, person)))
    }
}

impl Site {
    pub(crate) fn connect(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        if !self.ours(request) || request.body.len() > LONGEST {
            return refuse(responder, 403, "connect from the server's own page");
        }
        let body = json::parse(&String::from_utf8_lossy(&request.body)).unwrap_or(Value::Null);
        let challenge = body.get("challenge").and_then(Value::as_str).unwrap_or("");
        let whole =
            challenge.len() == CHALLENGE && challenge.bytes().all(|each| each.is_ascii_hexdigit());
        if !whole {
            return refuse(responder, 400, "start again from the terminal");
        }
        let given = entry(request).map_or(Ok(None), |token| self.door.grant(token, challenge))?;
        match given {
            Some(code) => {
                (self.noted)(self.inside(request).as_ref(), "connect");
                reply(
                    responder,
                    200,
                    &[],
                    &object(vec![("code", Value::String(code))]),
                )
            }
            None => refuse(responder, 401, "enter first"),
        }
    }

    pub(crate) fn connected(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        if request.body.len() > LONGEST {
            return refuse(responder, 413, "that is not a connection code");
        }
        let body = json::parse(&String::from_utf8_lossy(&request.body)).unwrap_or(Value::Null);
        let text = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or("");
        match self.door.taken(text("code"), text("verifier"))? {
            Some((token, person)) => {
                let told = object(vec![
                    ("token", Value::String(token)),
                    ("name", Value::String(person.name)),
                ]);
                reply(responder, 200, &[], &told)
            }
            None => {
                thread::sleep(SLOW);
                (self.noted)(None, "connect refused");
                refuse(responder, 401, "that connection code is not valid")
            }
        }
    }

    pub(crate) fn disconnect(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        if let Some(token) = bearer(request) {
            if let Some(person) = self.door.inside(token) {
                (self.noted)(Some(&person), "disconnect");
            }
            self.door.leave(token);
        }
        reply(responder, 200, &[], &object(Vec::new()))
    }
}

#[cfg(test)]
mod tests;
