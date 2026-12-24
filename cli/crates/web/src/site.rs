use crate::board::Boarded;
use crate::browsers::{self, Reaching};
use crate::crew::Crew;
use crate::directory::Provisioned;
use crate::door::Door;
use crate::keys;
use crate::mcp::Calls;
use crate::oauth::{self, Documents};
use crate::{pages, passkeys, wording};
use access::{People, Permission, Principal, SignOn};
use httpd::{Handler, Request, Responder, Server};
use json::Value;
use std::io::Write;
use std::net::TcpStream;
use std::sync::{Arc, OnceLock};

const WORKERS: usize = 8;
const HELD: &str = "the server is about to update; nothing can be changed for now";
const UPDATE: &str = "/api/server/update";
const APPS: &str = "/oauth/";
pub(crate) const CREW: &str = "/api/worker/";
const SIGNS: [&str; 7] = [
    "/api/enter",
    "/api/leave",
    "/api/stay",
    "/api/sso/saml",
    "/api/passkey/ask",
    "/api/passkey/enter",
    "/api/oauth/approve",
];
const COOKIE: &str = "entry";
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; font-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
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
    pub private: bool,
    pub sign_on: Option<Arc<dyn SignOn>>,
    pub provisioned: Option<Provisioned>,
    pub noted: Noted,
    pub board: Option<Boarded>,
    pub people: Option<Arc<dyn People>>,
    pub browsers: Option<Reaching>,
    pub documents: Option<Arc<dyn Documents>>,
    pub calls: Calls,
    pub crew: Option<Arc<dyn Crew>>,
}

pub type Noted = Box<dyn Fn(Option<&Principal>, &str) + Send + Sync>;

pub fn serve(mut site: Site) -> Result<Server, String> {
    let ready: Arc<OnceLock<Site>> = Arc::default();
    let serving = Arc::clone(&ready);
    let handler: Handler = Arc::new(move |request, responder| match serving.get() {
        Some(site) => site.answer(request, responder),
        None => refuse(responder, 503, "the server is starting; try again"),
    });
    let server = httpd::serve(&site.address, WORKERS, handler)?;
    let host = site.address.rsplit_once(':').map_or("", |(host, _)| host);
    site.address = format!("{host}:{}", server.port);
    let _ = ready.set(site);
    Ok(server)
}

pub(crate) fn port(host: &str) -> &str {
    let rest = match host.strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or("", |(_, rest)| rest),
        None => host.split_once(':').map_or("", |(_, rest)| rest),
    };
    rest.strip_prefix(':').unwrap_or(rest)
}

pub(crate) fn bare(host: &str) -> &str {
    match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(rest),
        None => host.split(':').next().unwrap_or(host),
    }
}

pub(crate) fn authority(url: &str) -> Option<&str> {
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

pub(crate) fn answer_with(mut socket: TcpStream, status: u16, value: &Value) {
    let body = value.to_json();
    let head = format!(
        "HTTP/1.1 {status} Answer\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let sent = socket.write_all(head.as_bytes());
    let _ = sent.and_then(|()| socket.write_all(body.as_bytes()));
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
    fn held_back(&self, request: &Request) -> bool {
        let path = request.path.as_str();
        let asks = matches!(request.method.as_str(), "GET" | "HEAD");
        let signs = SIGNS.contains(&path)
            || path.starts_with(APPS)
            || path.starts_with(CREW)
            || path == oauth::RESOURCE;
        let own = path.starts_with(UPDATE);
        !asks && !signs && !own && self.board.as_ref().is_some_and(|board| board.locked())
    }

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
        let public = self.url.as_deref().and_then(|url| {
            let (scheme, _) = url.split_once("://")?;
            let authority = authority(url)?;
            authority
                .eq_ignore_ascii_case(host)
                .then(|| format!("{scheme}://{authority}"))
        });
        let own = public.unwrap_or_else(|| format!("http://{host}"));
        let origin = request.header("origin");
        !host.is_empty() && origin.is_some_and(|origin| origin.eq_ignore_ascii_case(&own))
    }

    pub(crate) fn foreign(&self, request: &Request) -> bool {
        let sent = request
            .header("sec-fetch-site")
            .map(str::to_ascii_lowercase);
        let elsewhere = sent.is_some_and(|site| !matches!(site.as_str(), "same-origin" | "none"));
        elsewhere || (request.header("origin").is_some() && !self.ours(request))
    }

    pub(crate) fn entered(&self, request: &Request) -> Option<Principal> {
        self.door.inside(entry(request)?)
    }

    pub(crate) fn inside(&self, request: &Request) -> Option<Principal> {
        if self.foreign(request) {
            return None;
        }
        self.entered(request)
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
        if self.held_back(request) {
            return refuse(responder, 423, HELD);
        }
        if request.path.starts_with("/scim/v2/") {
            return self.scim(request, responder);
        }
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/api/me") => self.me(request, responder),
            ("PUT", "/api/me/language") => self.speak(request, responder),
            ("GET", "/api/sso") => self.sso(request, responder),
            ("GET", "/api/sso/back") => self.back(request, responder),
            ("GET", "/api/sso/metadata") => self.described(responder),
            ("POST", "/api/sso/saml") => self.posted(request, responder),
            ("POST", "/api/enter") => self.enter(request, responder),
            ("POST", "/api/leave") => self.leave(request, responder),
            ("GET", "/api/me/devices") => self.devices(request, responder),
            ("POST", "/api/leave/device") => self.ends(request, responder),
            ("POST", "/api/me/password") => self.repassword(request, responder),
            ("POST", "/api/leave/others") => self.alone(request, responder),
            ("POST", "/api/stay") => self.stay(request, responder),
            (_, oauth::RESOURCE) => self.mcp(request, responder),
            ("POST", path) if path.starts_with(CREW) => self.worker(request, responder),
            (_, path) if keys::takes(path) => self.keys(request, responder),
            (_, path) if oauth::takes(path) => self.oauth(request, responder),
            (_, path) if browsers::takes(path) => self.browser(request, responder),
            (_, path) if passkeys::takes(path) => self.passkey(request, responder),
            (_, path) if self.boards(path, request) => self.relay(request, responder),
            ("GET", path) => match pages::page(path) {
                Some(page) => {
                    let mut headers = GUARDS.to_vec();
                    headers.push(("Content-Type", page.kind));
                    responder.send(200, &headers, page.bytes)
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
        let text = |text: &String| Value::String(text.clone());
        let name = person.as_ref().map(|each| text(&each.name));
        let id = person.as_ref().map(|each| text(&each.id));
        let asked = request
            .query
            .strip_prefix("language=")
            .and_then(words::known);
        let saved = person.as_ref().and_then(|each| self.saved(each));
        let language = saved.or(asked).unwrap_or_else(words::code);
        let told = object(vec![
            ("name", name.unwrap_or(Value::Null)),
            ("id", id.unwrap_or(Value::Null)),
            ("brand", Value::String(sys::brand::name().to_string())),
            ("sso", Value::Bool(self.sign_on.is_some())),
            ("passkey", Value::Bool(self.place(request).is_some())),
            ("board", Value::Bool(person.is_some() && self.ready())),
            ("language", Value::String(language.to_string())),
            ("saved", Value::Bool(saved.is_some())),
            ("words", wording::all(language)),
            (
                "may",
                object(vec![
                    ("approve", may(Permission::Approve)),
                    ("drive", may(Permission::Drive)),
                    ("manage", may(Permission::Manage)),
                ]),
            ),
        ]);
        reply(responder, 200, &[], &told)
    }
}

#[cfg(test)]
pub(crate) mod tests;
