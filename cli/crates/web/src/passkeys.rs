mod given;
mod question;

use crate::entering::{DAY, SLOW};
use crate::site::{self, Site, authority, bare, cookie, object, refuse, reply};
use access::{Passkey, Passkeys, Principal};
use encoding::base64;
pub(crate) use given::Place;
use given::{Body, Refused, listed, no, now, text};
use httpd::{Request, Responder};
use json::Value;
use passkey::Asserted;
use question::{LASTS, Purpose};
use std::thread;

pub use question::Questions;

const COOKIE: &str = "passkey";
const LONGEST_BODY: usize = 16 * 1024;
const OLDER: &str = "that took too long; try again";
const WRONG: &str = "that is not your password";

pub fn takes(path: &str) -> bool {
    path == "/api/account" || path.starts_with("/api/passkey/")
}

type Told = Result<(Vec<String>, Value), Refused>;

impl Site {
    pub(crate) fn place(&self, request: &Request) -> Option<Place> {
        self.door.passkeys.as_ref()?;
        let host = request.header("host")?.to_ascii_lowercase();
        let public = self.url.as_deref().filter(|_| self.secure());
        let public = public.and_then(authority);
        let rp = bare(&host).to_string();
        if public.is_some_and(|public| public.eq_ignore_ascii_case(&host)) {
            return Some(Place {
                origin: format!("https://{host}"),
                rp,
            });
        }
        let listened = |port: &str| if port.is_empty() { "80" } else { port }.to_string();
        let here = listened(site::port(&host)) == listened(site::port(&self.address));
        (rp == "localhost" && here).then(|| Place {
            origin: format!("http://{host}"),
            rp,
        })
    }

    fn asking(&self, token: &str, lasts: u64) -> String {
        let secure = if self.secure() { "; Secure" } else { "" };
        format!(
            "{COOKIE}={token}; Path=/api/passkey; HttpOnly; SameSite=Strict; Max-Age={lasts}{secure}"
        )
    }

    pub(crate) fn passkey(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        let told = self.passkeyed(request);
        match told {
            Ok((cookies, value)) => {
                let each = |cookie: &String| ("Set-Cookie", cookie.clone());
                let cookies: Vec<(&str, String)> = cookies.iter().map(each).collect();
                let headers: Vec<(&str, &str)> = cookies
                    .iter()
                    .map(|(name, value)| (*name, value.as_str()))
                    .collect();
                reply(responder, 200, &headers, &value)
            }
            Err(Refused(status, why)) => {
                let person = self.inside(request);
                if person.is_some() && request.method == "POST" {
                    (self.noted)(person.as_ref(), "passkey refused");
                }
                refuse(responder, status, &why)
            }
        }
    }

    fn passkeyed(&self, request: &Request) -> Told {
        let passkeys = self.door.passkeys.as_deref();
        let passkeys = passkeys.ok_or_else(|| no(404, "this server has no passkeys"))?;
        let path = request.path.as_str();
        if (request.method.as_str(), path) == ("GET", "/api/account") {
            return self.account(request, passkeys);
        }
        if request.method != "POST" {
            return Err(no(405, "this page does not take that"));
        }
        if !self.ours(request) || request.body.len() > LONGEST_BODY {
            return Err(no(403, "ask from the server's own page"));
        }
        let body = json::parse(&String::from_utf8_lossy(&request.body));
        let body = Body(body.unwrap_or(Value::Null));
        if path == "/api/passkey/remove" {
            return self.remove(request, passkeys, &body);
        }
        let place = self.place(request);
        let place = place.ok_or_else(|| no(400, "passkeys need an https address or localhost"))?;
        match path {
            "/api/passkey/ask" => self.ask(&place),
            "/api/passkey/enter" => self.recognized(request, (passkeys, &place), &body),
            "/api/passkey/new" => self.make(request, (passkeys, &place), &body),
            "/api/passkey/add" => self.add(request, (passkeys, &place), &body),
            _ => Err(no(404, "there is no such page")),
        }
    }

    fn person(&self, request: &Request, passkeys: &dyn Passkeys) -> Result<Principal, Refused> {
        let person = self.inside(request).ok_or_else(|| no(401, "enter first"))?;
        let own = person.id == person.name && passkeys.handle(&person.name).is_some();
        match own {
            true => Ok(person),
            false => Err(no(403, "this account has no passkeys of its own here")),
        }
    }

    fn account(&self, request: &Request, passkeys: &dyn Passkeys) -> Told {
        let person = self.inside(request).ok_or_else(|| no(401, "enter first"))?;
        let held = self.person(request, passkeys).is_ok();
        let list = held.then(|| listed(&passkeys.of(&person.name)));
        let told = vec![
            ("name", text(&person.name)),
            ("passkeys", list.unwrap_or(Value::Null)),
        ];
        Ok((Vec::new(), object(told)))
    }

    fn ask(&self, place: &Place) -> Told {
        let asked = self.door.questions.ask(Purpose::Enter);
        let (token, challenge) = asked.map_err(|why| no(500, &why))?;
        let told = vec![
            ("challenge", text(&base64::encode_url(&challenge))),
            ("rp", text(&place.rp)),
        ];
        Ok((vec![self.asking(&token, LASTS.as_secs())], object(told)))
    }

    fn question(&self, request: &Request, purpose: &Purpose) -> Result<Vec<u8>, Refused> {
        let token = cookie(request, COOKIE).unwrap_or("");
        let found = self.door.questions.take(token, purpose);
        found.ok_or_else(|| no(400, OLDER))
    }

    fn recognized(&self, request: &Request, at: (&dyn Passkeys, &Place), body: &Body) -> Told {
        let challenge = self.question(request, &Purpose::Enter)?;
        let credential = self.door.in_turn(|| proven(at, &challenge, body));
        let credential = credential.map_err(|busy| no(429, &busy))?;
        let entry = credential.and_then(|credential| self.door.enter(&credential));
        let entry = entry.and_then(|entry| entry.ok_or_else(|| UNKNOWN.to_string()));
        let entry = entry.map_err(|why| {
            thread::sleep(SLOW);
            (self.noted)(None, "enter refused");
            no(401, &why)
        })?;
        (self.noted)(self.door.inside(&entry).as_ref(), "enter with a passkey");
        let cookies = vec![self.cookie(&entry, DAY), self.asking("", 0)];
        Ok((cookies, object(Vec::new())))
    }

    fn confirmed(&self, person: &Principal, body: &Body) -> Result<(), Refused> {
        let right = self.door.proves(&person.name, body.text("password"));
        if right.map_err(|busy| no(429, &busy))? {
            return Ok(());
        }
        thread::sleep(SLOW);
        (self.noted)(Some(person), "password refused");
        Err(no(403, WRONG))
    }

    fn make(&self, request: &Request, at: (&dyn Passkeys, &Place), body: &Body) -> Told {
        let (passkeys, place) = at;
        let person = self.person(request, passkeys)?;
        self.confirmed(&person, body)?;
        let handle = passkeys.handle(&person.name).unwrap_or_default();
        let asked = self.door.questions.ask(Purpose::Add(person.name.clone()));
        let (token, challenge) = asked.map_err(|why| no(500, &why))?;
        let taken = passkeys.of(&person.name);
        let told = vec![
            ("challenge", text(&base64::encode_url(&challenge))),
            ("rp", text(&place.rp)),
            ("brand", text(sys::brand::name())),
            ("handle", text(&base64::encode_url(&handle))),
            ("name", text(&person.name)),
            ("algorithm", Value::Number(f64::from(passkey::ALGORITHM))),
            (
                "taken",
                Value::Array(taken.iter().map(|each| text(&each.id)).collect()),
            ),
        ];
        Ok((vec![self.asking(&token, LASTS.as_secs())], object(told)))
    }

    fn add(&self, request: &Request, at: (&dyn Passkeys, &Place), body: &Body) -> Told {
        let (passkeys, place) = at;
        let person = self.person(request, passkeys)?;
        let challenge = self.question(request, &Purpose::Add(person.name.clone()))?;
        let (client, attestation) = (body.bytes("client"), body.bytes("attestation"));
        let made = passkey::registered(&client, &attestation, &place.expected(&challenge));
        let made = made.map_err(|why| no(400, &why))?;
        let kept = passkeys.keep(
            &person.name,
            Passkey {
                id: base64::encode_url(&made.id),
                key: made.key,
                name: body.text("name").to_string(),
                count: made.count,
                added: now(),
                used: 0,
            },
        );
        kept.map_err(|why| no(409, &why))?;
        (self.noted)(Some(&person), "passkey added");
        Ok((vec![self.asking("", 0)], object(Vec::new())))
    }

    fn remove(&self, request: &Request, passkeys: &dyn Passkeys, body: &Body) -> Told {
        let person = self.person(request, passkeys)?;
        self.confirmed(&person, body)?;
        let gone = passkeys.forget(&person.name, body.text("id"));
        gone.map_err(|why| no(404, &why))?;
        (self.noted)(Some(&person), "passkey removed");
        Ok((Vec::new(), object(Vec::new())))
    }
}

const UNKNOWN: &str = "unknown passkey";

fn proven(
    (passkeys, place): (&dyn Passkeys, &Place),
    challenge: &[u8],
    body: &Body,
) -> Result<String, String> {
    let id = base64::encode_url(&body.bytes("id"));
    let (person, found) = passkeys.find(&id).ok_or(UNKNOWN)?;
    let user = body.bytes("user");
    if !user.is_empty() && passkeys.handle(&person) != Some(user) {
        return Err(UNKNOWN.to_string());
    }
    let (client, data) = (body.bytes("client"), body.bytes("data"));
    let given = Asserted {
        client: &client,
        data: &data,
        signature: &body.bytes("signature"),
    };
    let count = passkey::asserted(&given, &found.key, &place.expected(challenge))?;
    passkeys.used(&id, count, now())
}

#[cfg(test)]
mod tests;
