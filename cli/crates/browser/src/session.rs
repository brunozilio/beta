use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use json::Value;

use crate::host::Link;
use crate::hub::{BrowserInfo, Resolved, no_browser};
use crate::value::{is_true, object, string, take, text, text_result};
use crate::{batch, files, find, relayed, spec};

mod server;

pub type Ask = Arc<dyn Fn(&str, &str) -> Option<String> + Send + Sync>;

pub const CALL_WAIT: Duration = Duration::from_secs(150);
pub const CONNECT_WAIT: Duration = Duration::from_secs(5);
const CONNECT_POLL: Duration = Duration::from_millis(250);
const PAIRING_WAIT: Duration = Duration::from_secs(120);

pub struct Session<'a> {
    pub key: &'a str,
    pub link: Link,
    pub root: &'a Path,
    pub ask: Option<&'a Ask>,
    pub cancel: &'a AtomicBool,
    pub connect_wait: Duration,
    pub relayed: bool,
}

impl Session<'_> {
    pub fn call(&self, name: &str, input: &Value) -> Value {
        if !spec::known(name) {
            return text_result(format!("Unknown browser tool \"{name}\"."), true);
        }
        if let Some(answer) = self.fallen_back(name, input) {
            return answer.unwrap_or_else(|message| text_result(message, true));
        }
        self.own(name, input)
    }

    fn own(&self, name: &str, input: &Value) -> Value {
        match name {
            "browser_batch" => batch::run(self, input),
            _ => self.dispatch(name, input, true),
        }
    }

    fn fallen_back(&self, name: &str, input: &Value) -> Option<Result<Value, String>> {
        static ALONE: AtomicBool = AtomicBool::new(false);
        static CHOSEN: AtomicBool = AtomicBool::new(false);
        let far = relayed::fallback().filter(|_| !self.relayed)?;
        let cancelled = || self.cancel.load(Ordering::SeqCst);
        if let Some(answer) = server::chosen((&CHOSEN, far.as_ref()), name, input) {
            return Some(Ok(answer));
        }
        if CHOSEN.load(Ordering::SeqCst) && !server::CHOOSING.contains(&name) {
            let call = (name, input);
            return Some(relayed::sent(far.as_ref(), self.root, call, &cancelled));
        }
        let answer = self.through((far.as_ref(), &ALONE), name, input);
        answer.or_else(|| {
            Some(Ok(server::told(
                &CHOSEN,
                (name, input),
                self.own(name, input),
            )))
        })
    }

    fn settled_on(&self, alone: &AtomicBool) -> Result<Resolved, String> {
        let wait = match alone.load(Ordering::SeqCst) {
            true => Duration::ZERO,
            false => self.connect_wait,
        };
        let resolved = self.resolved_within(wait);
        if let Ok(found) = &resolved {
            alone.store(*found == Resolved::NoneConnected, Ordering::SeqCst);
        }
        resolved
    }

    fn resolved_within(&self, wait: Duration) -> Result<Resolved, String> {
        let deadline = Instant::now() + wait;
        let mut resolved = self.link.resolve(self.key, self.cancel)?;
        while resolved == Resolved::NoneConnected
            && Instant::now() < deadline
            && !self.cancel.load(Ordering::SeqCst)
        {
            thread::sleep(CONNECT_POLL);
            resolved = self.link.resolve(self.key, self.cancel)?;
        }
        Ok(resolved)
    }

    fn through(
        &self,
        (far, alone): (&dyn relayed::Elsewhere, &AtomicBool),
        name: &str,
        input: &Value,
    ) -> Option<Result<Value, String>> {
        let cancelled = || self.cancel.load(Ordering::SeqCst);
        match self.settled_on(alone) {
            Ok(Resolved::NoneConnected) | Err(_) if !cancelled() => {}
            _ => return None,
        }
        Some(relayed::sent(far, self.root, (name, input), &cancelled))
    }

    pub fn dispatch(&self, name: &str, input: &Value, standalone: bool) -> Value {
        let answer = match name {
            "list_connected_browsers" => self.listed(),
            "select_browser" => self.select(input),
            "switch_browser" => self.switch(),
            _ => self
                .device()
                .and_then(|device| self.forward(&device, name, input, standalone)),
        };
        answer.unwrap_or_else(|message| text_result(message, true))
    }

    pub(crate) fn device(&self) -> Result<String, String> {
        match self.resolved_within(self.connect_wait)? {
            Resolved::Browser(device) => Ok(device),
            Resolved::NoneConnected => Err(no_browser()),
            Resolved::Several(browsers) => Err(several(&browsers)),
        }
    }

    fn forward(
        &self,
        device: &str,
        name: &str,
        input: &Value,
        standalone: bool,
    ) -> Result<Value, String> {
        let input = match name {
            "file_upload" if !self.relayed => files::attach(input, self.root, files::UPLOAD_LIMIT)?,
            _ => input.clone(),
        };
        let answer = self.ask(device, name, &input, standalone)?;
        Ok(match name {
            "find" if is_true(&answer, "isError") => answer,
            "find" => find::answer(text(&input, "query"), &answer, self.ask),
            "computer" if is_true(&input, "save_to_disk") && !self.relayed => {
                files::save_images(answer, self.root)
            }
            _ => well_formed(answer),
        })
    }

    pub fn ask(
        &self,
        device: &str,
        tool: &str,
        input: &Value,
        standalone: bool,
    ) -> Result<Value, String> {
        self.sent(device, (tool, input), standalone, CALL_WAIT)
    }

    pub(crate) fn ask_within(
        &self,
        device: &str,
        tool: &str,
        input: &Value,
        wait: Duration,
    ) -> Result<Value, String> {
        self.sent(device, (tool, input), true, wait)
    }

    fn sent(
        &self,
        device: &str,
        (tool, input): (&str, &Value),
        standalone: bool,
        wait: Duration,
    ) -> Result<Value, String> {
        let message = object(vec![
            ("type", string("call")),
            ("session", string(self.key)),
            ("tool", string(tool)),
            ("input", input.clone()),
            ("standalone", Value::Bool(standalone)),
            ("sites", Value::Array(vec![string("*")])),
        ]);
        let mut answer = self.link.call(device, message, wait, self.cancel)?;
        take(&mut answer, "tabs");
        Ok(answer)
    }

    fn listed(&self) -> Result<Value, String> {
        let browsers = self.link.browsers(self.cancel)?;
        if browsers.is_empty() {
            return Ok(text_result(no_browser(), true));
        }
        let chosen = self.link.chosen(self.key, self.cancel)?;
        let only = browsers.len() == 1;
        let listed = browsers
            .iter()
            .map(|browser| {
                let in_use = chosen.as_deref() == Some(browser.device_id.as_str())
                    || (only && chosen.is_none());
                object(vec![
                    ("deviceId", string(&browser.device_id)),
                    ("name", string(&browser.name)),
                    ("platform", string(&browser.platform)),
                    ("isLocal", Value::Bool(same_os(&browser.platform))),
                    ("inUse", Value::Bool(in_use)),
                ])
            })
            .collect();
        Ok(text_result(Value::Array(listed).to_json(), false))
    }

    fn select(&self, input: &Value) -> Result<Value, String> {
        let device = text(input, "deviceId").trim();
        if device.is_empty() {
            return Ok(text_result(
                "Give the deviceId of a browser from list_connected_browsers.",
                true,
            ));
        }
        if !self.link.choose(self.key, device, self.cancel)? {
            return Ok(text_result(
                format!(
                    "No connected browser has deviceId \"{device}\". Call list_connected_browsers for the current list."
                ),
                true,
            ));
        }
        let browsers = self.link.browsers(self.cancel)?;
        let name = browsers
            .iter()
            .find(|browser| browser.device_id == device)
            .map_or("", |browser| &browser.name);
        Ok(text_result(
            format!(
                "Selected browser \"{name}\" ({device}). Browser tools in this session now act in it; call tabs_context_mcp to see its tabs."
            ),
            false,
        ))
    }

    fn switch(&self) -> Result<Value, String> {
        let browser = self.link.pair(self.key, PAIRING_WAIT, self.cancel)?;
        Ok(text_result(
            format!(
                "Connected to browser \"{}\" ({}). Browser tools in this session now act in it; call tabs_context_mcp to see its tabs.",
                browser.name, browser.device_id
            ),
            false,
        ))
    }
}

fn well_formed(answer: Value) -> Value {
    if answer.get("content").and_then(Value::as_array).is_some() {
        return answer;
    }
    let shown = answer
        .as_str()
        .map_or_else(|| answer.to_json(), str::to_string);
    text_result(shown, false)
}

fn several(browsers: &[BrowserInfo]) -> String {
    let listed: Vec<String> = browsers
        .iter()
        .map(|browser| {
            format!(
                "- {} ({}, {})",
                browser.name, browser.device_id, browser.platform
            )
        })
        .collect();
    format!(
        "Several browsers are connected and none is selected for this session:\n{}\nAsk the user which one to use with AskUserQuestion (call list_connected_browsers for the details), then call select_browser with the chosen deviceId, or switch_browser to let the user pick inside Chrome.",
        listed.join("\n")
    )
}

fn same_os(platform: &str) -> bool {
    let platform = platform.to_ascii_lowercase();
    match std::env::consts::OS {
        "macos" => platform.contains("mac"),
        "windows" => platform.contains("win"),
        "linux" => platform.contains("linux") || platform.contains("cros"),
        other => platform.contains(other),
    }
}

#[cfg(test)]
mod tests;
