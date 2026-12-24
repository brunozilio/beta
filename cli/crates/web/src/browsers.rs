use crate::board::{Answer, STUCK, answered};
use crate::site::{Site, authority, refuse};
use access::{Permission, Principal};
use httpd::{Request, Responder};
use json::Value;
use std::sync::Arc;
use std::thread;

const ROOT: &str = "/api/browser";
const JSON: &str = "application/json;charset=utf-8";
const ZIP: &str = "application/zip";

pub trait Browsers: Send + Sync {
    fn seen(&self, person: &Principal) -> Result<Value, String>;

    fn packed(&self, person: &Principal, origin: &str) -> Result<Vec<u8>, String>;

    fn pause(&self, person: &Principal, off: bool) -> Result<(), String>;

    fn relay(&self, path: &str, request: &Request, responder: &mut Responder)
    -> Result<(), String>;
}

type Told = Result<(&'static str, Vec<u8>), String>;

pub(crate) fn takes(path: &str) -> bool {
    path == ROOT
        || path
            .strip_prefix(ROOT)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn act(path: &str) -> Option<&'static str> {
    match path {
        "/extension" => Some("browser install"),
        "/disconnect" => Some("browser disconnect"),
        "/reconnect" => Some("browser reconnect"),
        _ => None,
    }
}

fn told(browsers: &dyn Browsers, path: &str, person: &Principal, origin: &str) -> Told {
    match path {
        "/extension" => return browsers.packed(person, origin).map(|zip| (ZIP, zip)),
        "/disconnect" => browsers.pause(person, true)?,
        "/reconnect" => browsers.pause(person, false)?,
        _ => {}
    }
    let seen = browsers.seen(person)?;
    Ok((JSON, seen.to_json().into_bytes()))
}

impl Site {
    pub(crate) fn origin(&self, request: &Request) -> String {
        let host = request.header("host").unwrap_or_default();
        let public = self.url.as_deref().and_then(|url| {
            let (scheme, _) = url.split_once("://")?;
            let own = authority(url)?;
            own.eq_ignore_ascii_case(host)
                .then(|| format!("{scheme}://{own}"))
        });
        public.unwrap_or_else(|| format!("http://{host}"))
    }

    pub(crate) fn browser(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        let Some(browsers) = self.browsers.clone() else {
            return refuse(responder, 404, "this server reaches no browser");
        };
        let path = request.path.strip_prefix(ROOT).unwrap_or_default();
        let did = act(path);
        if let Some(relayed) = path.strip_prefix('/').filter(|_| did.is_none()) {
            return browsers.relay(relayed, request, responder);
        }
        let Some(person) = self.inside(request) else {
            return refuse(responder, 401, "enter first");
        };
        if !person.may(Permission::Drive) {
            let why = "your role on this server does not allow that; ask whoever manages it";
            return refuse(responder, 403, why);
        }
        match (request.method.as_str(), did) {
            ("GET", None) => {}
            ("POST", Some(did)) if self.ours(request) => (self.noted)(Some(&person), did),
            ("POST", Some(_)) => {
                return refuse(responder, 403, "ask from the server's own page");
            }
            _ => return refuse(responder, 405, "this page does not take that"),
        }
        let (path, origin) = (path.to_string(), self.origin(request));
        let socket = responder.take()?;
        let _ = socket.set_write_timeout(Some(STUCK));
        thread::spawn(move || {
            let answer = match told(browsers.as_ref(), &path, &person, &origin) {
                Ok((kind, body)) => (200, kind, body),
                Err(why) => {
                    let told = Value::Object(vec![("error".to_string(), Value::String(why))]);
                    (500, JSON, told.to_json().into_bytes())
                }
            };
            let (status, kind, body) = answer;
            let answer = Answer {
                status,
                kind,
                body,
                lasting: false,
            };
            answered(socket, &answer);
        });
        Ok(())
    }
}

pub type Reaching = Arc<dyn Browsers>;

#[cfg(test)]
mod tests;
