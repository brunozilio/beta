mod challenge;
mod elicit;
mod events;
mod meta;
mod notify;
mod rpc;
mod skills;
mod task;
mod turn;

pub use challenge::{Challenge, union};
pub use elicit::Person;
pub use events::{EventType, Heard, Listening, described_event};
pub use skills::{Skill, verified};

use json::Value;
use meta::{client, empty, extensions, meta, named_by};
use rpc::{Fault, envelope, object, string, text, with};
use sdk::ports::{Head, Http};

pub const MODERN: &str = "2026-07-28";
const LEGACY: &str = "2025-11-25";
const SESSION: &str = "mcp-session-id";
const MAX_PAGES: usize = 20;
pub const TASKS: &str = "io.modelcontextprotocol/tasks";
pub const SKILLS: &str = "io.modelcontextprotocol/skills";
pub const EVENTS: &str = "io.modelcontextprotocol/events";
pub const CLIENT_CREDENTIALS: &str = "io.modelcontextprotocol/oauth-client-credentials";
pub const ENTERPRISE: &str = "io.modelcontextprotocol/enterprise-managed-authorization";

enum Exchange {
    Answered(Result<Value, Fault>),
    Silent(u16, String),
}

pub struct Conn<'a> {
    http: &'a dyn Http,
    url: &'a str,
    headers: &'a [(String, String)],
    version: Option<String>,
    session: Option<String>,
    next: u64,
    offered: Value,
    challenge: Option<Challenge>,
}

fn refusal(status: u16, challenge: Option<&Challenge>) -> String {
    match challenge {
        Some(wanted) if wanted.wants_scope() => format!(
            "the MCP server needs more access ({}); connect the service again with /tools so the sign-in asks for it",
            wanted.scope.join(" ")
        ),
        _ => format!(
            "the MCP server refused the credentials ({status}); check the token variable of this connector"
        ),
    }
}

fn speaks_modern(found: &Value) -> bool {
    let versions = found.get("supportedVersions").and_then(Value::as_array);
    let listed = versions.unwrap_or_default().iter();
    listed
        .filter_map(Value::as_str)
        .any(|version| version == MODERN)
}

pub fn challenged(http: &dyn Http, url: &str) -> Option<Challenge> {
    let mut conn = Conn::fresh(http, url, &[]);
    let _ = conn.exchange("server/discover", empty());
    conn.challenge
}

impl<'a> Conn<'a> {
    fn fresh(http: &'a dyn Http, url: &'a str, headers: &'a [(String, String)]) -> Conn<'a> {
        Conn {
            http,
            url,
            headers,
            version: Some(MODERN.to_string()),
            session: None,
            next: 1,
            offered: Value::Null,
            challenge: None,
        }
    }

    pub fn open(
        http: &'a dyn Http,
        url: &'a str,
        headers: &'a [(String, String)],
    ) -> Result<Conn<'a>, String> {
        let mut conn = Conn::fresh(http, url, headers);
        match conn.exchange("server/discover", empty())? {
            Exchange::Answered(Ok(found)) if speaks_modern(&found) => {
                conn.offered = found.get("capabilities").cloned().unwrap_or(Value::Null);
                return Ok(conn);
            }
            Exchange::Answered(Err(fault)) if fault.modern() => return Err(fault.said()),
            Exchange::Silent(status, _) if (200..300).contains(&status) => {
                return Err(conn.silent(status, ""));
            }
            Exchange::Silent(status, body) if ![400, 404, 405].contains(&status) => {
                return Err(conn.silent(status, &body));
            }
            _ => {}
        }
        conn.initialize()?;
        Ok(conn)
    }

    fn initialize(&mut self) -> Result<(), String> {
        self.version = None;
        let params = object(vec![
            ("protocolVersion", string(LEGACY)),
            ("capabilities", extensions()),
            ("clientInfo", client()),
        ]);
        let found = self.request("initialize", params)?;
        let agreed = text(&found, "protocolVersion");
        self.version = Some(String::from(if agreed.is_empty() {
            LEGACY
        } else {
            agreed
        }));
        self.offered = found.get("capabilities").cloned().unwrap_or(Value::Null);
        let ready = envelope(None, "notifications/initialized", empty());
        self.streamed(
            &ready.to_json(),
            ("notifications/initialized", ""),
            &mut |_| true,
        )?;
        Ok(())
    }

    pub fn modern(&self) -> bool {
        self.version.as_deref() == Some(MODERN)
    }

    pub fn offers(&self, extension: &str) -> bool {
        let extensions = self.offered.get("extensions");
        extensions.and_then(|all| all.get(extension)).is_some()
    }

    pub fn extension(&self, extension: &str) -> Value {
        let extensions = self.offered.get("extensions");
        let found = extensions.and_then(|all| all.get(extension));
        found.cloned().unwrap_or(Value::Null)
    }

    pub fn challenge(&self) -> Option<&Challenge> {
        self.challenge.as_ref()
    }

    fn sent(&self, method: &str, name: &str) -> Vec<(String, String)> {
        let pair = |name: &str, value: &str| (name.to_string(), value.to_string());
        let mut headers = vec![
            pair("Content-Type", "application/json"),
            pair("Accept", "application/json, text/event-stream"),
        ];
        if let Some(version) = &self.version {
            headers.push(pair("MCP-Protocol-Version", version));
        }
        if self.modern() {
            headers.push(pair("Mcp-Method", method));
            if !name.is_empty() {
                headers.push(pair("Mcp-Name", name));
            }
        }
        headers.extend(self.headers.iter().cloned());
        if let Some(session) = &self.session {
            headers.push(pair(SESSION, session));
        }
        headers
    }

    fn streamed(
        &mut self,
        body: &str,
        (method, name): (&str, &str),
        more: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<(Head, String), String> {
        self.streamed_within(body, (method, name), None, more)
    }

    fn streamed_within(
        &mut self,
        body: &str,
        (method, name): (&str, &str),
        seconds: Option<u64>,
        more: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<(Head, String), String> {
        let mut raw: Vec<u8> = Vec::new();
        let mut collect = |_: &Head, bytes: &[u8]| {
            raw.extend_from_slice(bytes);
            more(bytes)
        };
        let sent = self.sent(method, name);
        let head = match seconds {
            Some(seconds) => {
                self.http
                    .stream_within(self.url, &sent, body, seconds, &mut collect)?
            }
            None => self.http.stream(self.url, &sent, body, &mut collect)?,
        };
        let text = String::from_utf8_lossy(&raw).into_owned();
        if matches!(head.status, 401 | 403) {
            self.challenge = challenge::read(&head.headers);
            return Err(refusal(head.status, self.challenge.as_ref()));
        }
        let session = |(name, _): &&(String, String)| name.eq_ignore_ascii_case(SESSION);
        if let Some((_, value)) = head.headers.iter().find(session) {
            self.session = Some(value.clone());
        }
        Ok((head, text))
    }

    fn numbered(&mut self, method: &str, params: Value) -> (u64, String, String) {
        let id = self.next;
        self.next += 1;
        let params = match self.modern() {
            true => with(&params, vec![("_meta", meta())]),
            false => params,
        };
        let name = named_by(method, &params);
        (id, envelope(Some(id), method, params).to_json(), name)
    }

    fn exchange(&mut self, method: &str, params: Value) -> Result<Exchange, String> {
        let (id, body, name) = self.numbered(method, params);
        let (head, text) = self.streamed(&body, (method, &name), &mut |_| true)?;
        Ok(match rpc::answer(&text, id) {
            Some(found) => Exchange::Answered(found),
            None => Exchange::Silent(head.status, text),
        })
    }

    fn silent(&self, status: u16, body: &str) -> String {
        match (200..300).contains(&status) {
            true => "the MCP server sent no answer; check that the url is its MCP address".into(),
            false => format!("the MCP server answered {status}: {}", body.trim()),
        }
    }

    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        match self.exchange(method, params)? {
            Exchange::Answered(found) => found.map_err(|fault| fault.said()),
            Exchange::Silent(status, body) => Err(self.silent(status, &body)),
        }
    }

    pub fn listed(
        &mut self,
        method: &str,
        key: &str,
        params: &Value,
    ) -> Result<Vec<Value>, String> {
        let mut all = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let asked = match &cursor {
                Some(next) => with(params, vec![("cursor", string(next))]),
                None => with(params, Vec::new()),
            };
            let page = self.request(method, asked)?;
            let found = page.get(key).and_then(Value::as_array);
            all.extend(found.unwrap_or_default().iter().cloned());
            cursor = page
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(str::to_string);
            if cursor.is_none() {
                break;
            }
        }
        Ok(all)
    }

    pub fn tools(&mut self) -> Result<Vec<Value>, String> {
        self.listed("tools/list", "tools", &empty())
    }
}

pub fn described(tool: &Value) -> String {
    let schema = tool.get("inputSchema").map(Value::to_json);
    format!(
        "- {}: {}\n  arguments: {}",
        text(tool, "name"),
        text(tool, "description").lines().next().unwrap_or(""),
        schema.unwrap_or_else(|| "{}".to_string())
    )
}

#[cfg(test)]
mod tests;
