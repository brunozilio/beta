use super::clients::{Client, found, here, place};
use super::form::field;
use crate::door::token;
use crate::links::{Link, SCOPES, TERMINAL, scoped};
use crate::site::{Site, entry, object, refuse, reply};
use access::{Permission, Principal};
use httpd::{Request, Responder};
use json::Value;

const CHALLENGE: usize = 43;
const STATE: usize = 2_048;

struct Asking {
    client: Client,
    redirect: String,
    state: String,
    challenge: String,
    scopes: Vec<String>,
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn encoded(text: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte);
    let each = |byte: u8| match plain(byte) {
        true => char::from(byte).to_string(),
        false => format!("%{byte:02X}"),
    };
    text.bytes().map(each).collect()
}

fn allowed(person: &Principal, scope: &str) -> bool {
    person.may(match scope {
        "approve" => Permission::Approve,
        "work" | "accounts" | "browser" => Permission::Drive,
        "manage" => Permission::Manage,
        _ => Permission::See,
    })
}

fn going(asking: &Asking, base: &str, (name, value): (&str, &str)) -> String {
    let joined = if asking.redirect.contains('?') {
        '&'
    } else {
        '?'
    };
    let mut to = format!("{}{joined}{name}={}", asking.redirect, encoded(value));
    if !asking.state.is_empty() {
        to.push_str(&format!("&state={}", encoded(&asking.state)));
    }
    format!("{to}&iss={}", encoded(base))
}

impl Site {
    fn asked(&self, request: &Request, query: &str) -> Result<Asking, String> {
        let given = |name: &str| field(query, name);
        let client = found(self.documents.as_deref(), &given("client_id"))?;
        let redirect = given("redirect_uri");
        if !client.takes(&redirect) {
            return Err("that client did not register this redirect_uri".to_string());
        }
        let (state, challenge) = (given("state"), given("code_challenge"));
        let proves = challenge.len() == CHALLENGE && given("code_challenge_method") == "S256";
        if given("response_type") != "code" || !proves || state.len() > STATE {
            return Err("ask for a code with an S256 code_challenge".to_string());
        }
        if !self.meant(request, &given("resource")) {
            return Err("this server has only its own MCP".to_string());
        }
        let wanted = scoped(&given("scope"));
        if wanted == [TERMINAL] && !here(&redirect) {
            return Err("a terminal connects from the computer it runs on".to_string());
        }
        let scopes = match wanted.is_empty() {
            true => SCOPES.map(str::to_string).to_vec(),
            false => wanted,
        };
        Ok(Asking {
            client,
            redirect,
            state,
            challenge,
            scopes,
        })
    }

    pub(crate) fn consent(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        let Some(person) = self.inside(request) else {
            return refuse(responder, 401, "enter first");
        };
        let asking = match self.asked(request, &request.query) {
            Ok(asking) => asking,
            Err(why) => return refuse(responder, 400, &why),
        };
        let alone = self.private && !person.may(Permission::Manage);
        let whole = asking.scopes == [TERMINAL];
        let board = self.board.as_ref().filter(|_| !whole);
        let squads = board.map(|board| board.squads(&person, alone));
        let scopes = asking.scopes.iter().filter(|scope| allowed(&person, scope));
        let cancelled = going(&asking, &self.origin(request), ("error", "access_denied"));
        let told = object(vec![
            ("client", text(&asking.client.shown(&asking.redirect))),
            ("place", text(&place(&asking.redirect))),
            (
                "scopes",
                Value::Array(scopes.map(|scope| text(scope)).collect()),
            ),
            ("squads", squads.unwrap_or(Value::Array(Vec::new()))),
            ("cancel", text(&cancelled)),
        ]);
        reply(responder, 200, &[], &told)
    }

    pub(crate) fn approve(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        if !self.ours(request) {
            return refuse(responder, 403, "connect from the server's own page");
        }
        let Some(person) = self.inside(request) else {
            return refuse(responder, 401, "enter first");
        };
        let body = json::parse(&String::from_utf8_lossy(&request.body)).unwrap_or(Value::Null);
        let given = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or("");
        let asking = match self.asked(request, given("query")) {
            Ok(asking) => asking,
            Err(why) => return refuse(responder, 400, &why),
        };
        let mut scopes = scoped(given("scopes"));
        scopes.retain(|scope| asking.scopes.contains(scope) && allowed(&person, scope));
        if scopes.is_empty() {
            return refuse(responder, 400, "choose at least one thing it can access");
        }
        let link = Link {
            id: token()?,
            client: asking.client.id.clone(),
            name: asking.client.shown(&asking.redirect),
            scopes,
            squad: Some(given("squad").to_string()).filter(|squad| !squad.is_empty()),
            renews: false,
        };
        let promised = (link, asking.redirect.clone(), asking.challenge.clone());
        let code = entry(request).map_or(Ok(None), |entry| self.door.promise(entry, promised))?;
        let Some(code) = code else {
            return refuse(responder, 401, "enter first");
        };
        let whole = asking.scopes == [TERMINAL];
        (self.noted)(Some(&person), if whole { "connect" } else { "mcp connect" });
        let to = going(&asking, &self.origin(request), ("code", &code));
        reply(responder, 200, &[], &object(vec![("to", text(&to))]))
    }

    pub(crate) fn links(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        let Some(person) = self.inside(request) else {
            return refuse(responder, 401, "enter first");
        };
        let found = self.door.held().entries.links(&person.id);
        let each = found.into_iter().map(|(link, at)| {
            object(vec![
                ("id", text(&link.id)),
                ("name", text(&link.name)),
                ("scopes", text(&link.scopes.join(" "))),
                ("squad", text(link.squad.as_deref().unwrap_or(""))),
                ("at", Value::Number(at as f64 * 1000.0)),
            ])
        });
        let address = format!("{}{}", self.origin(request), super::RESOURCE);
        let told = object(vec![
            ("address", text(&address)),
            ("links", Value::Array(each.collect())),
        ]);
        reply(responder, 200, &[], &told)
    }

    pub(crate) fn unlink(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        if !self.ours(request) {
            return refuse(responder, 403, "ask from the server's own page");
        }
        let Some(person) = self.inside(request) else {
            return refuse(responder, 401, "enter first");
        };
        let body = json::parse(&String::from_utf8_lossy(&request.body)).unwrap_or(Value::Null);
        let id = body.get("id").and_then(Value::as_str).unwrap_or("");
        if self.door.held().entries.unlink(&person.id, id) {
            (self.noted)(Some(&person), "mcp disconnect");
        }
        self.links(request, responder)
    }
}
