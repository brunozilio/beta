mod entering;
mod route;

use super::asked::Wanted;
use super::attached::{Attached, finished};
use super::place::{Place, begun};
use crate::app::{front, machine};
use crate::screen::Screen;
use commands::views::cloud::{ADDRESS, KEPT};
use json::Value;
use route::Linked;
use sdk::ports::{Headers, Http as _, Vault};
use std::io::Write;
use std::path::Path;
use words::tr;

pub const ENDED: &str = "your access to this server ended; connect to it again";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cloud {
    pub address: String,
    pub token: String,
}

pub struct Reached {
    pub cloud: Cloud,
    pub linked: Linked,
}

impl Cloud {
    pub(super) fn headers(&self) -> Vec<(String, String)> {
        vec![
            ("Authorization".into(), format!("Bearer {}", self.token)),
            ("Content-Type".into(), "application/json".into()),
        ]
    }

    pub fn connect(&self, after: &str) -> Result<Linked, String> {
        route::connect(self, after)
    }

    fn forget(&self, vault: &dyn Vault) -> Result<(), String> {
        let url = format!("{}/api/connect/leave", self.address);
        let headers: &Headers = &self.headers();
        let _ = local::http::Http.post_within(&url, headers, "{}", 10);
        vault.put(KEPT, None)
    }
}

fn kept(vault: &dyn Vault) -> Option<Cloud> {
    let value = vault.get(KEPT).ok().flatten()?;
    let text = |name: &str| Some(value.get(name)?.as_str()?.to_string());
    Some(Cloud {
        address: text(ADDRESS)?,
        token: text("token")?,
    })
}

fn keep(vault: &dyn Vault, cloud: &Cloud) -> Result<(), String> {
    let text = |text: &str| Value::String(text.to_string());
    let value = Value::Object(vec![
        (ADDRESS.to_string(), text(&cloud.address)),
        ("token".to_string(), text(&cloud.token)),
    ]);
    vault.put(KEPT, Some(&value))
}

pub fn reach<W: Write + Send + 'static>(
    screen: &Screen<W>,
    home: &str,
    address: &str,
) -> Result<Option<Reached>, String> {
    let (_, vault) = machine::stores(home);
    let old = kept(vault.as_ref());
    if let Some(cloud) = old.clone().filter(|old| old.address == address) {
        match cloud.connect("") {
            Ok(linked) => return Ok(Some(Reached { cloud, linked })),
            Err(problem) if problem == ENDED => {}
            Err(problem) => return Err(problem),
        }
    }
    let Some(cloud) = entering::enter(screen, address)? else {
        return Ok(None);
    };
    if let Some(old) = old {
        old.forget(vault.as_ref())?;
    }
    keep(vault.as_ref(), &cloud)?;
    let linked = cloud.connect("")?;
    Ok(Some(Reached { cloud, linked }))
}

pub fn forgotten(home: &str) -> Result<Option<String>, String> {
    let (_, vault) = machine::stores(home);
    let Some(cloud) = kept(vault.as_ref()) else {
        return Ok(None);
    };
    cloud.forget(vault.as_ref())?;
    Ok(Some(cloud.address))
}

pub fn said(left: Option<String>) -> String {
    match left {
        Some(address) => tr!("Disconnected from {}.", address),
        None => tr!("This terminal is not connected to a server.").to_string(),
    }
}

pub fn leave(home: &str) -> Result<(), String> {
    let (store, _) = machine::stores(home);
    machine::speak(&store);
    let told = said(forgotten(home)?);
    let _ = writeln!(std::io::stdout(), "{told}");
    Ok(())
}

fn inside(root: &str, folder: &str) -> String {
    Path::new(root).join(folder).to_string_lossy().into_owned()
}

pub fn run(home: &str, to: Option<&str>, wanted: &Wanted) -> Result<(), String> {
    let (store, vault) = machine::stores(home);
    machine::speak(&store);
    local::private_folder(Path::new(home))?;
    let last = || kept(vault.as_ref()).map(|cloud| cloud.address);
    let address = to.map(str::to_string).or_else(last).ok_or_else(|| {
        tr!(
            "this terminal is not connected to a server yet; run {} connect <address>",
            sys::brand::name()
        )
    })?;
    let screen = Screen::new(front::opened());
    let Some(Reached { cloud, linked }) = reach(&screen, home, &address)? else {
        return Ok(());
    };
    let root = match wanted.folder.as_str() {
        "" => linked.root,
        folder => inside(&linked.root, folder),
    };
    let session = begun(&linked.viewer, &root, &wanted.resume)?;
    let mut attached = Attached {
        screen: &screen,
        home,
        place: Place::Cloud(cloud, linked.link),
        viewer: linked.viewer,
        session,
        root,
        voice: None,
        lender: None,
        hands: None,
    };
    let ended = attached.run()?;
    finished(&attached, ended);
    Ok(())
}

#[cfg(test)]
mod tests;
