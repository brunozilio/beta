use std::sync::atomic::AtomicBool;

use httpd::{Request, Responder};

use crate::extension::{self, from_the_web, web_build};
use crate::home::Home;
use crate::host::{self, proof};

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

#[cfg(test)]
mod tests;
