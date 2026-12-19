use crate::settings::{Settings, safe};
use crate::token::{Expected, claims};
use access::{Admitted, Begun, Principal, SignOn};
use encoding::base64;
use encoding::sha256::sha256;
use json::Value;
use sdk::ports::{Clock, Http, Random};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const LASTS_MS: i64 = 10 * 60_000;
const MOST: usize = 1_000;
const TOKEN: usize = 43;
const FORM: &str = "application/x-www-form-urlencoded";

struct Waiting {
    nonce: String,
    verifier: String,
    until: i64,
}

#[derive(Clone)]
struct Places {
    authorize: String,
    token: String,
    userinfo: Option<String>,
}

pub struct Oidc {
    pub settings: Settings,
    pub back: String,
    pub http: Arc<dyn Http>,
    pub clock: Arc<dyn Clock>,
    pub random: Arc<dyn Random>,
    waiting: Mutex<HashMap<String, Waiting>>,
    places: Mutex<Option<Places>>,
}

fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

fn percent(text: &str) -> String {
    let each = |byte: u8| match byte {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
            char::from(byte).to_string()
        }
        _ => format!("%{byte:02X}"),
    };
    text.bytes().map(each).collect()
}

fn form(fields: &[(&str, &str)]) -> String {
    let each = |(name, value): &(&str, &str)| format!("{name}={}", percent(value));
    fields.iter().map(each).collect::<Vec<_>>().join("&")
}

fn text(value: &Value, name: &str) -> Option<String> {
    let found = value.get(name).and_then(Value::as_str)?;
    (!found.is_empty()).then(|| found.to_string())
}

fn groups(claims: &Value, name: &str) -> Option<Vec<String>> {
    let found = claims.get(name)?;
    if let Some(one) = found.as_str() {
        return Some(vec![one.to_string()]);
    }
    let list = found.as_array()?.iter();
    Some(list.filter_map(Value::as_str).map(str::to_string).collect())
}

impl Oidc {
    pub fn new(
        settings: Settings,
        back: String,
        (http, clock, random): (Arc<dyn Http>, Arc<dyn Clock>, Arc<dyn Random>),
    ) -> Oidc {
        Oidc {
            settings,
            back,
            http,
            clock,
            random,
            waiting: Mutex::default(),
            places: Mutex::default(),
        }
    }

    fn places(&self) -> Result<Places, String> {
        if let Some(known) = held(&self.places).clone() {
            return Ok(known);
        }
        let issuer = &self.settings.issuer;
        let address = format!("{issuer}/.well-known/openid-configuration");
        let unreachable = |why: &str| format!("cannot read {address}: {why}");
        let reply = self
            .http
            .get(&address, &[])
            .map_err(|why| unreachable(&why))?;
        if reply.status != 200 {
            return Err(unreachable(&format!("it answered {}", reply.status)));
        }
        let found = json::parse(&reply.body).map_err(|_| unreachable("it is not JSON"))?;
        if text(&found, "issuer")
            .as_deref()
            .map(|each| each.trim_end_matches('/'))
            != Some(issuer)
        {
            return Err(unreachable("it describes another issuer"));
        }
        let place = |name: &str| text(&found, name).filter(|address| safe(address));
        let missing = || unreachable("it names no address to sign in");
        let places = Places {
            authorize: place("authorization_endpoint").ok_or_else(missing)?,
            token: place("token_endpoint").ok_or_else(missing)?,
            userinfo: place("userinfo_endpoint"),
        };
        *held(&self.places) = Some(places.clone());
        Ok(places)
    }

    fn exchanged(&self, places: &Places, code: &str, verifier: &str) -> Result<Value, String> {
        let settings = &self.settings;
        let mut fields = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", self.back.as_str()),
            ("client_id", settings.client.as_str()),
            ("code_verifier", verifier),
        ];
        if !settings.secret.is_empty() {
            fields.push(("client_secret", settings.secret.as_str()));
        }
        let headers = [
            ("content-type".to_string(), FORM.to_string()),
            ("accept".to_string(), "application/json".to_string()),
        ];
        let reply = self.http.post(&places.token, &headers, &form(&fields))?;
        let body = json::parse(&reply.body).unwrap_or(Value::Null);
        if reply.status != 200 {
            let why = text(&body, "error").unwrap_or_else(|| reply.status.to_string());
            return Err(format!("the identity provider refused the sign-in: {why}"));
        }
        Ok(body)
    }

    fn asked(&self, places: &Places, body: &Value, person: &str) -> Vec<String> {
        let (Some(address), Some(token)) = (&places.userinfo, text(body, "access_token")) else {
            return Vec::new();
        };
        let headers = [("authorization".to_string(), format!("Bearer {token}"))];
        let reply = self.http.get(address, &headers).ok();
        let found = reply.filter(|reply| reply.status == 200);
        let found = found.and_then(|reply| json::parse(&reply.body).ok());
        let same = found.filter(|found| text(found, "sub").as_deref() == Some(person));
        let groups = same.and_then(|found| groups(&found, &self.settings.groups));
        groups.unwrap_or_default()
    }
}

impl SignOn for Oidc {
    fn begin(&self) -> Result<Begun, String> {
        let places = self.places()?;
        let state = self.random.token(TOKEN);
        let waiting = Waiting {
            nonce: self.random.token(TOKEN),
            verifier: self.random.token(TOKEN),
            until: self.clock.now_ms() + LASTS_MS,
        };
        let challenge = base64::encode_url(&sha256(waiting.verifier.as_bytes()));
        let query = form(&[
            ("response_type", "code"),
            ("client_id", &self.settings.client),
            ("redirect_uri", &self.back),
            ("scope", &self.settings.scopes),
            ("state", &state),
            ("nonce", &waiting.nonce),
            ("code_challenge", challenge.trim_end_matches('=')),
            ("code_challenge_method", "S256"),
        ]);
        let mut list = held(&self.waiting);
        let now = self.clock.now_ms();
        list.retain(|_, each| each.until > now);
        if list.len() >= MOST {
            return Err("too many people are signing in at once; try again in a minute".into());
        }
        list.insert(state.clone(), waiting);
        let mark = if places.authorize.contains('?') {
            '&'
        } else {
            '?'
        };
        Ok(Begun {
            url: format!("{}{mark}{query}", places.authorize),
            state,
        })
    }

    fn finish(&self, state: &str, code: &str) -> Result<Admitted, String> {
        let now = self.clock.now_ms();
        let waiting = held(&self.waiting).remove(state);
        let waiting = waiting
            .filter(|each| each.until > now)
            .ok_or("this sign-in took too long or was already used; start again")?;
        let places = self.places()?;
        let body = self.exchanged(&places, code, &waiting.verifier)?;
        let token = text(&body, "id_token").ok_or("the identity provider sent no identity")?;
        let expected = Expected {
            issuer: &self.settings.issuer,
            client: &self.settings.client,
            nonce: &waiting.nonce,
            now: now as f64 / 1000.0,
        };
        let claims = claims(&token, &expected)?;
        let person = text(&claims, "sub").unwrap_or_default();
        let groups = groups(&claims, &self.settings.groups)
            .unwrap_or_else(|| self.asked(&places, &body, &person));
        let names = ["email", "preferred_username", "name"];
        let name = names.iter().find_map(|name| text(&claims, name));
        let name = name.unwrap_or_else(|| person.clone());
        let role = self.settings.role(&groups);
        let role = role.ok_or_else(|| {
            format!("{name} signed in, but no group of theirs has access; ask who runs this server")
        })?;
        let id = format!("sso:{person}");
        Ok(Admitted {
            principal: Principal { id, name, role },
            lasts: self.settings.lasts,
        })
    }
}

#[cfg(test)]
mod tests;
