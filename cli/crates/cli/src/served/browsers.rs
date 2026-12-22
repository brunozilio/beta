use super::board::person;
use access::{Principal, Role};
use board::{Board, kept_for};
use browser::{Home, served};
use httpd::{Request, Responder};
use json::Value;
use remote::audit::By;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const ROOT: &str = "/api/browser";
const OWN: &str = "own";
const INSTALL: &str =
    "no browser is connected; the person installs the extension in Settings, Browser";
const OFF: &str = "using your own browser is off on this server; ask an administrator";

pub struct Browsers {
    pub home: PathBuf,
    pub board: Arc<Board>,
    pub published: bool,
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    let each = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(each).collect())
}

impl Browsers {
    pub(super) fn call(
        &self,
        principal: &Principal,
        client: &str,
        asked: (&str, &Value),
    ) -> Result<Value, String> {
        let (home, _) = self.of(principal)?.ok_or(OFF)?;
        if !home.enabled() || home.paused() {
            return Err(INSTALL.to_string());
        }
        let fields = [("tool", asked.0), ("client", client)];
        let by = By {
            who: principal.clone(),
            via: "mcp",
        };
        by.note(&self.home, "tool", &fields);
        served::call(&home, &format!("mcp-{}-{client}", principal.id), asked)
    }

    pub(super) fn of(&self, principal: &Principal) -> Result<Option<(Home, String)>, String> {
        let folder = self.board.own_folder(&person(principal, false))?;
        Ok(folder.map(|folder| match principal.role {
            Role::Owner => (Home::own(&folder), OWN.to_string()),
            _ => {
                let name = folder.file_name().unwrap_or_default().to_string_lossy();
                (Home::lent(&folder), name.into_owned())
            }
        }))
    }
}

fn named(home: &Path, name: &str) -> Option<Home> {
    match name {
        OWN => Some(Home::own(home)),
        _ => kept_for(home, name).map(|folder| Home::lent(&folder)),
    }
}

impl web::Browsers for Browsers {
    fn seen(&self, principal: &Principal) -> Result<Value, String> {
        let Some((home, _)) = self.of(principal)? else {
            return Ok(object(vec![("allowed", Value::Bool(false))]));
        };
        let seen = served::seen(&home)?;
        let browsers = seen.browsers.into_iter().map(|each| {
            object(vec![
                ("name", Value::String(each.name)),
                ("outdated", Value::Bool(each.outdated)),
            ])
        });
        let mut told = vec![
            ("allowed", Value::Bool(true)),
            ("installed", Value::Bool(seen.installed)),
            ("paused", Value::Bool(seen.paused)),
            ("browsers", Value::Array(browsers.collect())),
        ];
        let here = home.extension();
        if principal.role == Role::Owner && !self.published && here.is_dir() {
            let folder = here.to_string_lossy().into_owned();
            told.push(("folder", Value::String(folder)));
        }
        Ok(object(told))
    }

    fn packed(&self, principal: &Principal, origin: &str) -> Result<Vec<u8>, String> {
        let (home, name) = self.of(principal)?.ok_or(OFF)?;
        let first = !home.enabled();
        let zip = served::packed(&home, origin, &format!("{ROOT}/{name}"))?;
        if first {
            self.board.renewed(&person(principal, false));
        }
        Ok(zip)
    }

    fn pause(&self, principal: &Principal, off: bool) -> Result<(), String> {
        let (home, _) = self.of(principal)?.ok_or(OFF)?;
        match home.enabled() {
            true => served::pause(&home, off),
            false => Err("install the extension first".to_string()),
        }
    }

    fn relay(
        &self,
        path: &str,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        let found = path.split_once('/');
        let found = found.and_then(|(name, rest)| Some((named(&self.home, name)?, rest)));
        match found {
            Some((home, rest)) => served::relay(&home, rest, request, responder),
            None => responder.text(404, "not found"),
        }
    }
}

#[cfg(test)]
mod tests;
