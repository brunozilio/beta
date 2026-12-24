use std::sync::atomic::AtomicBool;

use httpd::{Request, Responder};

use json::Value;
use std::path::Path;

use crate::extension::{self, from_the_web, web_build};
use crate::home::Home;
use crate::host::{self, proof};
use crate::session::{CONNECT_WAIT, Session};
use crate::spec;
use crate::tools::{read_only, uploads};
use crate::value::{is_true, list, text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chrome {
    pub name: String,
    pub outdated: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    pub installed: bool,
    pub paused: bool,
    pub browsers: Vec<Chrome>,
}

pub fn seen(home: &Home) -> Result<Seen, String> {
    if !home.enabled() {
        return Ok(Seen::default());
    }
    let linked = host::host(home)?.browsers(&AtomicBool::new(false))?;
    let current = web_build();
    let browsers = linked.into_iter().map(|each| Chrome {
        outdated: from_the_web(&each.build) && each.build != current,
        name: each.name,
    });
    Ok(Seen {
        installed: true,
        paused: home.paused(),
        browsers: browsers.collect(),
    })
}

pub fn packed(home: &Home, origin: &str, path: &str) -> Result<Vec<u8>, String> {
    let key = home.secret()?;
    home.pause(false)?;
    home.put_on_the_web()?;
    host::host(home)?;
    let path = format!("{path}/{}", proof::address(&key));
    Ok(extension::packed(origin, &path, &key))
}

pub fn relay(
    home: &Home,
    path: &str,
    request: &Request,
    responder: &mut Responder,
) -> Result<(), String> {
    let key = home.kept_secret().filter(|_| home.on_the_web());
    let known = key.zip(path.split_once('/')).filter(|(key, (shown, _))| {
        let address = proof::address(key);
        proof::same(shown.as_bytes(), address.as_bytes())
    });
    match known {
        Some((key, (_, part))) => host::relay(home, &key, (part, request), responder),
        None => responder.text(404, "not found"),
    }
}

pub fn pause(home: &Home, off: bool) -> Result<(), String> {
    home.pause(off)?;
    host::host(home)?.drop_all(&AtomicBool::new(false))
}

pub fn close() {
    host::drop_every_browser();
}

const FILES: [&str; 3] = ["file_upload", "upload_image", "switch_browser"];
const NO_FILES: &str =
    "a connected app cannot send or keep files through the browser; ask the person to do it";

fn files(name: &str, input: &Value) -> bool {
    let nested = list(input, "actions").iter().any(|action| {
        let input = action.get("input").unwrap_or(&Value::Null);
        files(text(action, "name"), input)
    });
    let keeps = is_true(input, "save_to_disk") || !uploads(name, input).is_empty();
    FILES.contains(&name) || keeps || nested
}

pub fn offered() -> Vec<Value> {
    let all = spec::tools().iter();
    let fit = all.filter(|tool| !FILES.contains(&text(tool, "name")));
    fit.map(|tool| {
        let name = text(tool, "name");
        let field = |from: &str, to: &str| {
            let value = tool.get(from).cloned().unwrap_or(Value::Null);
            (to.to_string(), value)
        };
        let looks = Value::Bool(name != "tabs_context_mcp" && read_only(name, &Value::Null));
        Value::Object(vec![
            field("name", "name"),
            field("description", "description"),
            field("inputSchema", "inputSchema"),
            (
                "annotations".to_string(),
                Value::Object(vec![
                    ("readOnlyHint".to_string(), looks),
                    ("openWorldHint".to_string(), Value::Bool(true)),
                ]),
            ),
        ])
    })
    .collect()
}

pub fn offers(name: &str) -> bool {
    spec::known(name) && !FILES.contains(&name)
}

pub fn call(home: &Home, key: &str, (name, input): (&str, &Value)) -> Result<Value, String> {
    if files(name, input) {
        return Err(NO_FILES.to_string());
    }
    let session = Session {
        key,
        link: host::host(home)?,
        root: Path::new("/"),
        ask: None,
        cancel: &AtomicBool::new(false),
        connect_wait: CONNECT_WAIT,
        relayed: false,
    };
    Ok(session.call(name, input))
}

#[cfg(test)]
mod tests;
