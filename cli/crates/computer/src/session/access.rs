use super::{Desk, said};
use crate::port::App;
use json::Value;
use sdk::Output;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub apps: Vec<App>,
    pub reason: String,
    pub clipboard_read: bool,
    pub clipboard_write: bool,
    pub system_keys: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Deny,
    Background,
    Foreground,
}

pub trait Consent {
    fn ask(&self, wanted: &Wanted) -> Decision;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Grant {
    pub app: App,
    pub foreground: bool,
    pub clipboard_read: bool,
    pub clipboard_write: bool,
    pub system_keys: bool,
}

fn named<'a>(apps: &'a [App], name: &str) -> Option<&'a App> {
    let same = |each: &str| each.eq_ignore_ascii_case(name.trim());
    apps.iter().find(|app| same(&app.id) || same(&app.name))
}

impl Desk {
    pub(super) fn grant(&self, app: &str) -> Option<&Grant> {
        self.grants
            .iter()
            .find(|grant| grant.app.id.eq_ignore_ascii_case(app))
    }

    pub(super) fn approved(&self, name: &str) -> Result<App, String> {
        let apps: Vec<App> = self.grants.iter().map(|each| each.app.clone()).collect();
        named(&apps, name)
            .cloned()
            .ok_or_else(|| format!("{name} is not approved; call request_access for it first"))
    }

    pub(super) fn request(
        &mut self,
        input: &Value,
        consent: &dyn Consent,
    ) -> Result<Output, String> {
        let names = input.get("apps").and_then(Value::as_array);
        let names = names.filter(|each| !each.is_empty());
        let names = names.ok_or("apps must list at least one application")?;
        let installed = self.desktop.apps()?;
        let (mut apps, mut unknown) = (Vec::new(), Vec::new());
        for name in names.iter().filter_map(Value::as_str) {
            match named(&installed, name) {
                Some(app) => apps.push(app.clone()),
                None => unknown.push(name.to_string()),
            }
        }
        if apps.is_empty() {
            let known: Vec<&str> = installed.iter().map(|app| app.name.as_str()).collect();
            return Err(format!(
                "no such application: {}; open ones are {}",
                unknown.join(", "),
                known.join(", ")
            ));
        }
        let flag = |name: &str| input.get(name) == Some(&Value::Bool(true));
        let wanted = Wanted {
            apps,
            reason: input
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            clipboard_read: flag("clipboardRead"),
            clipboard_write: flag("clipboardWrite"),
            system_keys: flag("systemKeyCombos"),
        };
        let decision = consent.ask(&wanted);
        if decision == Decision::Deny {
            return Err("the person did not allow it; do not ask again unless they say so".into());
        }
        for app in &wanted.apps {
            self.grants.retain(|grant| grant.app.id != app.id);
            self.grants.push(Grant {
                app: app.clone(),
                foreground: decision == Decision::Foreground,
                clipboard_read: wanted.clipboard_read,
                clipboard_write: wanted.clipboard_write,
                system_keys: wanted.system_keys,
            });
        }
        let missing = match unknown.is_empty() {
            true => String::new(),
            false => format!("\nnot found: {}", unknown.join(", ")),
        };
        said(format!("{}{missing}", self.granted()))
    }

    pub(super) fn granted(&self) -> String {
        if self.grants.is_empty() {
            return "no application is approved".to_string();
        }
        let lines = self.grants.iter().map(|grant| {
            let flags = [
                (grant.foreground, "may use the real pointer and keyboard"),
                (grant.clipboard_read, "clipboard read"),
                (grant.clipboard_write, "clipboard write"),
                (grant.system_keys, "system keys"),
            ];
            let held: Vec<&str> = flags
                .iter()
                .filter(|(on, _)| *on)
                .map(|(_, f)| *f)
                .collect();
            let held = match held.is_empty() {
                true => "in the background".to_string(),
                false => held.join(", "),
            };
            format!("{} ({}): {held}", grant.app.name, grant.app.id)
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    pub(super) fn read_clipboard(&mut self) -> Result<Output, String> {
        if !self.grants.iter().any(|grant| grant.clipboard_read) {
            return Err("reading the clipboard is not approved; request clipboardRead".into());
        }
        said(self.desktop.clipboard()?)
    }

    pub(super) fn write_clipboard(&mut self, input: &Value) -> Result<Output, String> {
        if !self.grants.iter().any(|grant| grant.clipboard_write) {
            return Err("writing the clipboard is not approved; request clipboardWrite".into());
        }
        let text = input.get("text").and_then(Value::as_str);
        self.desktop.set_clipboard(text.ok_or("text is missing")?)?;
        said("written")
    }

    pub(super) fn open(&mut self, input: &Value) -> Result<Output, String> {
        let name = input.get("app").and_then(Value::as_str);
        let app = self.approved(name.ok_or("app is missing")?)?;
        let windows = self.visible()?;
        let found = windows
            .iter()
            .find(|window| window.owner.is_none() && window.app.eq_ignore_ascii_case(&app.id));
        let Some(window) = found else {
            self.desktop.launch(&app)?;
            self.focus = None;
            self.opening = Some(app.id);
            return said(format!("opening {}; take a screenshot shortly", app.name));
        };
        self.opening = None;
        self.raise(window.id);
        self.focus = Some(window.id);
        said(format!("{} is in front for this session", app.name))
    }
}
