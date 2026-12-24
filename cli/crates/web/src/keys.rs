use crate::door::{Door, token};
use crate::entries::{Entry, KEY, now};
use crate::links::{Link, SCOPES, WORKER};
use crate::oauth::allowed;
use crate::site::{Site, entry, object, refuse, reply};
use access::Principal;
use httpd::{Request, Responder};
use json::Value;

const PAGE: &str = "/api/keys";
const END: &str = "/api/keys/end";
const NAME: usize = 60;
const MOST: usize = 20;
const DAY: u64 = 24 * 3_600;
const YEAR: u64 = 365 * DAY;
const SHORT: u64 = 90 * DAY;

pub fn takes(path: &str) -> bool {
    path == PAGE || path == END
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn named(given: &str) -> Option<String> {
    let name = given.chars().filter(|each| !each.is_control());
    let name: String = name.take(NAME).collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

impl Door {
    fn keyed(&self, entry: &str, name: String) -> Result<Option<String>, String> {
        let Some(person) = self.inside(entry) else {
            return Ok(None);
        };
        let mut held = self.held();
        let mark = held.entries.get(entry).and_then(|found| found.mark);
        if held.entries.links(&person.id, true).len() >= MOST {
            return Err(format!("you have {MOST} API keys; delete one first"));
        }
        let scopes = SCOPES.into_iter().chain([WORKER]);
        let scopes = scopes.filter(|scope| allowed(&person, scope));
        let link = Link {
            id: token()?,
            client: KEY.to_string(),
            name,
            scopes: scopes.map(str::to_string).collect(),
            squad: None,
            renews: false,
        };
        let lasts = if mark.is_some() { YEAR } else { SHORT };
        let entry = Entry::ending(person, mark, now() + lasts).linked(link);
        held.entries.put(entry).map(Some)
    }
}

impl Site {
    fn kept_keys(&self, person: &Principal) -> Value {
        let found = self.door.held().entries.links(&person.id, true);
        let each = found.into_iter().map(|(link, at)| {
            object(vec![
                ("id", text(&link.id)),
                ("name", text(&link.name)),
                ("at", Value::Number(at as f64 * 1000.0)),
            ])
        });
        Value::Array(each.collect())
    }

    pub(crate) fn keys(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        let Some(person) = self.inside(request) else {
            return refuse(responder, 401, "enter first");
        };
        let told = |made: Option<&str>| {
            let mut fields = vec![("keys", self.kept_keys(&person))];
            fields.extend(made.map(|key| ("key", text(key))));
            object(fields)
        };
        if request.method == "GET" && request.path == PAGE {
            return reply(responder, 200, &[], &told(None));
        }
        if request.method != "POST" || !self.ours(request) {
            return refuse(responder, 403, "ask from the server's own page");
        }
        let body = json::parse(&String::from_utf8_lossy(&request.body)).unwrap_or(Value::Null);
        let given = |name: &str| body.get(name).and_then(Value::as_str).unwrap_or("");
        if request.path == END {
            if self.door.held().entries.unlink(&person.id, given("id")) {
                (self.noted)(Some(&person), "api key delete");
            }
            return reply(responder, 200, &[], &told(None));
        }
        let Some(name) = named(given("name")) else {
            return refuse(responder, 400, "give the key a name");
        };
        let made = entry(request).map_or(Ok(None), |entry| self.door.keyed(entry, name));
        match made {
            Ok(Some(key)) => {
                (self.noted)(Some(&person), "api key create");
                reply(responder, 200, &[], &told(Some(&key)))
            }
            Ok(None) => refuse(responder, 401, "enter first"),
            Err(why) => refuse(responder, 409, &why),
        }
    }
}

#[cfg(test)]
mod tests;
