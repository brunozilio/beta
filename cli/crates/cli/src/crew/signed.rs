use builtin::tools::connector::grant::{self, Grant};
use json::Value;
use local::clock::Clock;
use local::http::Http;
use local::random::Random;
use providers::support::oauth::{challenge, form, query_value};
use remote::files;
use sdk::ports::{Browser as _, Callback as _, Clock as _, Http as _, Random as _};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use words::tr;
use worker::program::Access;

const KEPT: &str = "worker.json";
const SCOPE: &str = "worker";
const PATH: &str = "/callback";
const WAIT: Duration = Duration::from_secs(600);

#[derive(Clone, Default)]
pub struct Signed {
    pub address: String,
    pub id: String,
    key: String,
    grant: Grant,
}

pub struct Held {
    home: PathBuf,
    signed: Mutex<Signed>,
}

fn text(value: &Value, name: &str) -> String {
    let found = value.get(name).and_then(Value::as_str);
    found.unwrap_or_default().to_string()
}

fn object(fields: Vec<(&str, &str)>) -> Value {
    let each = |(name, value): (&str, &str)| (name.to_string(), Value::String(value.to_string()));
    Value::Object(fields.into_iter().map(each).collect())
}

impl Signed {
    pub fn keyed(address: &str, id: &str, key: &str) -> Signed {
        Signed {
            address: address.to_string(),
            id: id.to_string(),
            key: key.to_string(),
            grant: Grant::default(),
        }
    }

    pub fn read(home: &Path) -> Option<Signed> {
        let kept = files::load(home, KEPT);
        let signed = Signed {
            address: text(&kept, "address"),
            id: text(&kept, "id"),
            key: text(&kept, "key"),
            grant: Grant {
                access: text(&kept, "access"),
                refresh: text(&kept, "refresh"),
                client_id: text(&kept, "client"),
                token_url: format!("{}/oauth/token", text(&kept, "address")),
                ..Grant::default()
            },
        };
        let whole = !signed.address.is_empty() && !signed.id.is_empty();
        whole.then_some(signed)
    }

    pub fn keep(&self, home: &Path) -> Result<(), String> {
        let kept = object(vec![
            ("address", &self.address),
            ("id", &self.id),
            ("key", &self.key),
            ("access", &self.grant.access),
            ("refresh", &self.grant.refresh),
            ("client", &self.grant.client_id),
        ]);
        files::store(home, KEPT, &kept)
    }

    pub fn kept_in(self, home: &Path) -> Held {
        Held {
            home: home.to_path_buf(),
            signed: Mutex::new(self),
        }
    }

    pub fn revoke(&self) {
        if !self.grant.refresh.is_empty() {
            let body = form(&[("token", &self.grant.refresh)]);
            let _ = Http.post_within(
                &format!("{}/oauth/revoke", self.address),
                &sent(),
                &body,
                15,
            );
        }
    }
}

pub fn forget(home: &Path) -> Result<(), String> {
    files::store(home, KEPT, &Value::Object(Vec::new()))
}

impl Access for Held {
    fn token(&self) -> Result<String, String> {
        let signed = self.signed.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(match signed.key.is_empty() {
            true => signed.grant.access.clone(),
            false => signed.key.clone(),
        })
    }

    fn renewed(&self, _refused: &str) -> Result<String, String> {
        let mut signed = self.signed.lock().unwrap_or_else(PoisonError::into_inner);
        let again = || {
            tr!(
                "{} no longer takes this worker's sign-in; run `{} worker connect {}` again",
                signed.address,
                sys::brand::name(),
                signed.address
            )
        };
        if signed.grant.refresh.is_empty() {
            return Err(again());
        }
        let body = form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", &signed.grant.refresh),
            ("client_id", &signed.grant.client_id),
        ]);
        let reply = Http.post(&signed.grant.token_url, &sent(), &body)?;
        let fresh = grant::tokens(&reply.body, Clock.now_ms(), &signed.grant);
        signed.grant = fresh.map_err(|_| again())?;
        signed.keep(&self.home)?;
        Ok(signed.grant.access.clone())
    }
}

fn sent() -> Vec<(String, String)> {
    let kind = "application/x-www-form-urlencoded".to_string();
    vec![("Content-Type".to_string(), kind)]
}

fn registered(address: &str, redirect: &str) -> Result<Grant, String> {
    let name = tr!("Worker {}", super::named());
    let body = Value::Object(vec![
        ("client_name".to_string(), Value::String(name)),
        (
            "redirect_uris".to_string(),
            Value::Array(vec![Value::String(redirect.to_string())]),
        ),
    ]);
    let headers = vec![("Content-Type".to_string(), "application/json".to_string())];
    let reply = Http.post(
        &format!("{address}/oauth/register"),
        &headers,
        &body.to_json(),
    )?;
    let told = json::parse(&reply.body).unwrap_or(Value::Null);
    match text(&told, "client_id") {
        id if id.is_empty() => Err(tr!(
            "{} did not answer as a server of {} ({})",
            address,
            sys::brand::name(),
            reply.status
        )),
        client_id => Ok(Grant {
            client_id,
            token_url: format!("{address}/oauth/token"),
            ..Grant::default()
        }),
    }
}

pub fn browsed(address: &str, id: &str) -> Result<Signed, String> {
    let callback = local::callback::Callback::new(WAIT);
    let listening = callback.listen(0, PATH)?;
    let client = registered(address, &listening.redirect)?;
    let (state, verifier) = (Random.token(32), Random.token(64));
    let challenge = challenge(&verifier);
    let asked = form(&[
        ("response_type", "code"),
        ("client_id", &client.client_id),
        ("redirect_uri", &listening.redirect),
        ("state", &state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("scope", SCOPE),
    ]);
    let page = format!("{address}/own/authorize?{asked}");
    let _ = writeln!(
        std::io::stdout(),
        "{}",
        tr!(
            "Sign in on the page that opened in your browser, or open this address:\n{}",
            page
        )
    );
    let _ = local::browser::Browser.open(&page, None);
    let arrived = callback.next(listening.listener, &state, &[])?;
    let issuer = query_value(&arrived.query, "iss");
    let signed = match issuer.as_deref() == Some(address) {
        true => callback.code(arrived.answer),
        false => Err(tr!("the answer came from another server; try again").to_string()),
    };
    let signed = signed.and_then(|code| {
        let body = form(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &listening.redirect),
            ("client_id", &client.client_id),
            ("code_verifier", &verifier),
        ]);
        let reply = Http.post(&client.token_url, &sent(), &body)?;
        grant::tokens(&reply.body, Clock.now_ms(), &client)
    });
    let problem = signed.as_ref().err().map(String::as_str);
    callback.finish(arrived.answer, problem)?;
    Ok(Signed {
        address: address.to_string(),
        id: id.to_string(),
        key: String::new(),
        grant: signed?,
    })
}
