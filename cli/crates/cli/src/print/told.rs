use super::front::{object, text};
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};
use std::io::Write;
use std::sync::{Mutex, PoisonError};

pub struct Told<W>(Mutex<(W, String)>);

impl<W: Write + Send> Told<W> {
    pub fn new(out: W) -> Told<W> {
        Told(Mutex::new((out, String::new())))
    }

    fn kept(&self, session: &str) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (out, last) = &mut *held;
        if last == session {
            return;
        }
        *last = session.to_string();
        let line = object(vec![("type", text("session")), ("session", text(session))]);
        let _ = writeln!(out, "{}", line.to_json());
        let _ = out.flush();
    }
}

impl<W: Write + Send> Hook for Told<W> {
    fn name(&self) -> &str {
        "session_told"
    }

    fn event(&self) -> &str {
        "MessagesAppended"
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, ctx: &HookCtx, _event: &Event) -> Result<HookResult, String> {
        self.kept(ctx.session);
        Ok(HookResult::default())
    }
}

#[cfg(test)]
mod tests;
