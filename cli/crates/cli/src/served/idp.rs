mod plan;
mod shown;

use super::company::{self, Reach};
use super::directory::{provisioning, token};
use super::kept;
use super::settings::{published, settings};
use board::Company;
use builtin::store::Store;
use encoding::base64;
use encoding::sha256::sha256;
use json::Value;
use plan::{Planned, plan};
use sdk::ports::Random;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

pub struct Idp {
    home: PathBuf,
    random: Arc<dyn Random>,
    started: String,
}

fn text(from: Option<&Value>, name: &str) -> String {
    let found = from.and_then(|from| from.get(name)).and_then(Value::as_str);
    found.unwrap_or_default().trim().to_string()
}

fn fingerprint(home: &Path, user: &Value) -> String {
    let server = user.get("server");
    let sso = server.and_then(|server| server.get("sso"));
    let secret = |name: String| kept::secret(home, &name).unwrap_or_default();
    let parts = [
        sso.map(Value::to_json).unwrap_or_default(),
        secret(text(sso, "secret")),
        text(server, "url"),
        provisioning(user).map(secret).unwrap_or_default(),
    ];
    base64::encode(&sha256(parts.join("\0").as_bytes()))
}

fn checked(
    home: &Path,
    planned: &Planned,
    noted: company::Noted,
) -> Result<Option<Arc<dyn access::SignOn>>, String> {
    let secret = |name: &str| kept::pending(home, &planned.changes, name);
    let url = settings(&planned.user).url;
    let reach = Reach {
        secret: &secret,
        noted,
    };
    let sign_on = company::sign_on(&planned.user, url.as_deref(), reach)?;
    token(&planned.user, &secret)?;
    Ok(sign_on)
}

fn addressed(url: &Value) -> Result<&str, String> {
    let url = url.as_str().unwrap_or("").trim().trim_end_matches('/');
    let host = url.strip_prefix("https://").unwrap_or("");
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':');
    match !host.is_empty() && host.len() <= 253 && host.chars().all(plain) {
        true => Ok(url),
        false => Err("write the address people open, like https://tasks.example.com".to_string()),
    }
}

fn host(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    rest[..end].to_string()
}

impl Idp {
    pub fn new(home: &Path, random: Arc<dyn Random>) -> Idp {
        let user = Self::configured(home).unwrap_or(Value::Null);
        Idp {
            started: fingerprint(home, &user),
            home: home.to_path_buf(),
            random,
        }
    }

    fn configured(home: &Path) -> Result<Value, String> {
        let store = crate::app::machine::kept(&home.to_string_lossy());
        Ok(store.config()?.unwrap_or(Value::Null))
    }

    fn told(&self, user: &Value, token: Option<String>) -> Value {
        let mut told = shown::shown(&self.home, user);
        let restart = fingerprint(&self.home, user) != self.started;
        if let Value::Object(fields) = &mut told {
            fields.push(("restart".to_string(), Value::Bool(restart)));
            if let Some(token) = token {
                fields.push(("token".to_string(), Value::String(token)));
            }
        }
        told
    }

    fn kept(&self, planned: Planned) -> Result<Value, String> {
        checked(&self.home, &planned, Arc::new(|_| {}))?;
        kept::keep(&self.home, &planned.changes)?;
        let store = crate::app::machine::kept(&self.home.to_string_lossy());
        store.save_config(&planned.user)?;
        Ok(self.told(&planned.user, planned.token))
    }
}

impl Company for Idp {
    fn read(&self) -> Result<Value, String> {
        Ok(self.told(&Self::configured(&self.home)?, None))
    }

    fn change(&self, given: &Value) -> Result<Value, String> {
        let user = Self::configured(&self.home)?;
        if let Some(url) = given.get("url") {
            let user = published(user, addressed(url)?);
            let store = crate::app::machine::kept(&self.home.to_string_lossy());
            store.save_config(&user)?;
            return Ok(self.told(&user, None));
        }
        self.kept(plan(&self.home, &user, given, self.random.as_ref())?)
    }

    fn token(&self) -> Result<Value, String> {
        let user = Self::configured(&self.home)?;
        self.kept(plan::token(&user, self.random.as_ref())?)
    }

    fn test(&self, given: &Value) -> Result<Value, String> {
        let user = Self::configured(&self.home)?;
        let planned = plan(&self.home, &user, given, self.random.as_ref())?;
        let heard = Arc::new(Mutex::new(Vec::<String>::new()));
        let noted = Arc::clone(&heard);
        let noted: company::Noted = Arc::new(move |text: &str| {
            let mut all = noted.lock().unwrap_or_else(PoisonError::into_inner);
            all.push(text.to_string());
        });
        let sign_on = checked(&self.home, &planned, noted)?;
        let sign_on = sign_on.ok_or("choose how people sign in first")?;
        let begun = sign_on.begin(None).map_err(|why| {
            let all = heard.lock().unwrap_or_else(PoisonError::into_inner);
            all.last().cloned().unwrap_or(why)
        })?;
        let reached = Value::String(host(&begun.url));
        Ok(Value::Object(vec![("reached".to_string(), reached)]))
    }
}

#[cfg(test)]
mod tests;
