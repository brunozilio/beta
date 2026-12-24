mod access;
mod input;
mod view;

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;

use crate::port::{Desktop, Display, Window, halted};
use json::Value;
use sdk::Output;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub use access::{Consent, Decision, Wanted};
#[cfg(target_os = "macos")]
pub(crate) use view::shrunk;

const LONGEST_WAIT: f64 = 100.0;
const SLICE: Duration = Duration::from_millis(50);

pub struct Desk {
    desktop: Box<dyn Desktop>,
    grants: Vec<access::Grant>,
    order: Vec<u64>,
    cursor: (i32, i32),
    pressed: Option<Window>,
    focus: Option<u64>,
    opening: Option<String>,
    display: Option<String>,
}

fn said(text: impl Into<String>) -> Result<Output, String> {
    Ok(Output::from(text.into()))
}

fn seconds(input: &Value) -> Result<Duration, String> {
    let given = input.get("duration").and_then(Value::as_f64);
    let given = given.filter(|each| (0.0..=LONGEST_WAIT).contains(each));
    given
        .map(Duration::from_secs_f64)
        .ok_or_else(|| format!("duration must be seconds from 0 to {LONGEST_WAIT}"))
}

fn paused(time: Duration, cancel: &AtomicBool) -> Result<(), String> {
    let start = Instant::now();
    while start.elapsed() < time {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled".to_string());
        }
        thread::sleep(SLICE.min(time.saturating_sub(start.elapsed())));
    }
    Ok(())
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.let_go();
    }
}

impl Desk {
    pub fn new(desktop: Box<dyn Desktop>) -> Desk {
        Desk {
            desktop,
            grants: Vec::new(),
            order: Vec::new(),
            cursor: (0, 0),
            pressed: None,
            focus: None,
            opening: None,
            display: None,
        }
    }

    pub fn call(
        &mut self,
        name: &str,
        input: &Value,
        consent: &dyn Consent,
        cancel: &AtomicBool,
    ) -> Result<Output, String> {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled".to_string());
        }
        match name {
            "request_access" => self.request(input, consent),
            "list_granted_applications" => said(self.granted()),
            "computer_batch" => self.batch(input, consent, cancel),
            _ => self.act(name, input, cancel),
        }
    }

    fn act(&mut self, name: &str, input: &Value, cancel: &AtomicBool) -> Result<Output, String> {
        if name == "wait" {
            paused(seconds(input)?, cancel)?;
            return said("waited");
        }
        if self.grants.is_empty() {
            return Err("no application is approved yet; call request_access first".to_string());
        }
        match name {
            "screenshot" => self.screenshot(),
            "zoom" => self.zoom(input),
            "switch_display" => self.switch(input),
            "open_application" => self.open(input),
            "read_clipboard" => self.read_clipboard(),
            "write_clipboard" => self.write_clipboard(input),
            "type" => self.typed(input, cancel),
            "key" => self.pressed_key(input, cancel),
            "hold_key" => self.held_key(input, cancel),
            _ => self.pointed(name, input),
        }
    }

    fn batch(
        &mut self,
        input: &Value,
        consent: &dyn Consent,
        cancel: &AtomicBool,
    ) -> Result<Output, String> {
        let actions = input.get("actions").and_then(Value::as_array);
        let actions = actions.filter(|each| !each.is_empty());
        let actions = actions.ok_or("actions must list at least one action")?;
        let mut whole = Output::default();
        for (at, each) in actions.iter().enumerate() {
            let action = each.get("action").and_then(Value::as_str).unwrap_or("");
            halted(cancel)?;
            let nests = matches!(action, "computer_batch" | "request_access");
            let outcome = match crate::spec::known(action) && !nests {
                true => self.call(action, each, consent, cancel),
                false => Err(format!("{action:?} cannot run in a batch")),
            };
            let outcome = outcome.map_err(|problem| {
                let done = whole.text.trim_end();
                format!("action {} ({action}) failed: {problem}\n{done}", at + 1)
            })?;
            whole.text += &format!("{action}: {}\n", outcome.text);
            whole.images.extend(outcome.images);
        }
        Ok(whole)
    }

    fn screen(&mut self) -> Result<Display, String> {
        let displays = self.desktop.displays()?;
        let chosen = self.display.as_deref();
        let found = displays
            .iter()
            .find(|each| Some(each.name.as_str()) == chosen);
        let found = found.or_else(|| displays.first());
        found
            .cloned()
            .ok_or_else(|| "no display was found".to_string())
    }

    fn visible(&mut self) -> Result<Vec<Window>, String> {
        let mut windows = self.desktop.windows()?;
        windows.retain(|window| self.grant(&window.app).is_some());
        self.order.retain(|id| windows.iter().any(|w| w.id == *id));
        let new: Vec<u64> = windows
            .iter()
            .map(|window| window.id)
            .filter(|id| !self.order.contains(id))
            .collect();
        self.focus_opened(&windows, &new);
        self.order.splice(0..0, new);
        let order = &self.order;
        windows.sort_by_key(|window| {
            let place = order.iter().position(|id| *id == window.id);
            (window.owner.is_none(), place)
        });
        Ok(windows)
    }

    fn focus_opened(&mut self, windows: &[Window], new: &[u64]) {
        let Some(app) = &self.opening else {
            return;
        };
        let opened = windows.iter().find(|window| {
            window.owner.is_none()
                && new.contains(&window.id)
                && window.app.eq_ignore_ascii_case(app)
        });
        if let Some(window) = opened {
            self.focus = Some(window.id);
            self.opening = None;
        }
    }

    fn raise(&mut self, window: u64) {
        self.order.retain(|id| *id != window);
        self.order.insert(0, window);
    }
}
