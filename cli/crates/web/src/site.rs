use crate::board::Board;
use crate::directory::Provisioned;
use crate::door::Door;
use crate::{live, pages, wording};
use access::{Permission, Principal, SignOn};
use httpd::{Handler, Request, Responder, Server};
use json::Value;
use std::sync::Arc;
use std::thread;

const WORKERS: usize = 8;
const COOKIE: &str = "entry";
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
pub(crate) const GUARDS: [(&str, &str); 5] = [
    ("Content-Security-Policy", POLICY),
    ("X-Content-Type-Options", "nosniff"),
    ("Referrer-Policy", "no-referrer"),
    ("Cache-Control", "no-store"),
    ("X-Frame-Options", "DENY"),
];

pub struct Site {
    pub address: String,
    pub url: Option<String>,
    pub door: Door,
    pub daemon: u16,
    pub sign_on: Option<Arc<dyn SignOn>>,
    pub provisioned: Option<Provisioned>,
    pub noted: Noted,
    pub board: Option<Board>,
}

pub type Noted = Box<dyn Fn(&str, &str) + Send + Sync>;

pub fn serve(site: Site) -> Result<Server, String> {
    let address = site.address.clone();
    let site = Arc::new(site);
    let handler: Handler = Arc::new(move |request, responder| site.answer(request, responder));
    httpd::serve(&address, WORKERS, handler)
}

fn bare(host: &str) -> &str {
    match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(rest),
        None => host.split(':').next().unwrap_or(host),
    }
}

fn authority(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    rest.split('/').next()
}

pub(crate) fn object(fields: Vec<(&str, Value)>) -> Value {
    let each = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(each).collect())
}

pub(crate) fn reply(
    responder: &mut Responder,
    status: u16,
    extra: &[(&str, &str)],
    value: &Value,
) -> Result<(), String> {
    let mut headers = GUARDS.to_vec();
    headers.push(("Content-Type", "application/json"));
    headers.extend_from_slice(extra);
    responder.send(status, &headers, value.to_json().as_bytes())
}

pub(crate) fn refuse(responder: &mut Responder, status: u16, text: &str) -> Result<(), String> {
    let told = object(vec![("error", Value::String(text.to_string()))]);
    reply(responder, status, &[], &told)
}

pub(crate) fn entry(request: &Request) -> Option<&str> {
    cookie(request, COOKIE)
}

pub(crate) fn cookie<'a>(request: &'a Request, wanted: &str) -> Option<&'a str> {
    let cookies = request.header("cookie")?;
    let mut pairs = cookies
        .split(';')
        .filter_map(|each| each.trim().split_once('='));
    pairs
        .find(|(name, _)| *name == wanted)
        .map(|(_, value)| value)
}

impl Site {
    fn known(&self, host: &str) -> bool {
        let public = self.url.as_deref().and_then(authority);
        let local = matches!(bare(host), "127.0.0.1" | "localhost" | "::1");
        local || public.is_some_and(|public| public.eq_ignore_ascii_case(host))
    }

    pub(crate) fn secure(&self) -> bool {
        self.url
            .as_deref()
            .is_some_and(|url| url.starts_with("https://"))
    }

    pub(crate) fn ours(&self, request: &Request) -> bool {
        let host = request.header("host").unwrap_or("");
        let origin = request.header("origin").and_then(authority);
        origin.is_some_and(|origin| origin.eq_ignore_ascii_case(host))
    }

    pub(crate) fn inside(&self, request: &Request) -> Option<Principal> {
        self.door.inside(entry(request)?)
    }

    pub(crate) fn cookie(&self, value: &str, lasts: u32) -> String {
        let secure = if self.secure() { "; Secure" } else { "" };
        format!("{COOKIE}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={lasts}{secure}")
    }

    fn answer(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        if !self.known(request.header("host").unwrap_or("")) {
            return refuse(
                responder,
                403,
                "this address is not the server's; set server.url",
            );
        }
        if request.path.starts_with("/scim/v2/") {
            return self.scim(request, responder);
        }
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/api/live") => self.live(request, responder),
            ("GET", "/api/me") => self.me(request, responder),
            ("GET", "/api/sso") => self.sso(responder),
            ("GET", "/api/sso/back") => self.back(request, responder),
            ("POST", "/api/enter") => self.enter(request, responder),
            ("POST", "/api/leave") => self.leave(request, responder),
            (_, path) if self.boards(path, request) => self.relay(request, responder),
            ("GET", path) => match pages::page(path) {
                Some(page) => {
                    let mut headers = GUARDS.to_vec();
                    headers.push(("Content-Type", page.kind));
                    responder.send(200, &headers, page.text.as_bytes())
                }
                None if path.starts_with("/api/") => refuse(responder, 401, "enter first"),
                None => refuse(responder, 404, "there is no such page"),
            },
            _ => refuse(responder, 405, "this page does not take that"),
        }
    }

    fn me(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        let person = self.inside(request);
        let may = |permission| {
            let allowed = person.as_ref().is_some_and(|each| each.may(permission));
            Value::Bool(allowed)
        };
        let name = person.as_ref().map(|each| Value::String(each.name.clone()));
        let told = object(vec![
            ("name", name.unwrap_or(Value::Null)),
            ("brand", Value::String(sys::brand::name().to_string())),
            ("sso", Value::Bool(self.sign_on.is_some())),
            (
                "board",
                Value::Bool(person.as_ref().is_some_and(|each| self.shows(each))),
            ),
            ("language", Value::String(words::code().to_string())),
            ("words", wording::all()),
            (
                "may",
                object(vec![
                    ("approve", may(Permission::Approve)),
                    ("drive", may(Permission::Drive)),
                    ("start", may(Permission::Start)),
                    ("end", may(Permission::End)),
                ]),
            ),
        ]);
        reply(responder, 200, &[], &told)
    }

    fn live(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        let key = request.header("sec-websocket-key");
        let (true, Some(key)) = (self.ours(request), key) else {
            return refuse(responder, 403, "open this from the server's own page");
        };
        let Some(person) = self.inside(request) else {
            return refuse(responder, 401, "enter first");
        };
        let pass = self.door.pass(person)?;
        let accept = ws::accept_key(key);
        let socket = responder.upgrade(&[
            ("Upgrade", "websocket"),
            ("Connection", "Upgrade"),
            ("Sec-WebSocket-Accept", &accept),
        ])?;
        let daemon = self.daemon;
        thread::spawn(move || live::bridge(socket, daemon, &pass));
        Ok(())
    }
}

#[cfg(test)]
mod tests;
