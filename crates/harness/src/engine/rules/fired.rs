use super::Rules;
use crate::engine::Seat;
use runtime::held;
use sdk::hook::{Event, HookResult};
use sdk::{Attempt, Decision, Message, Past};

impl Rules<'_> {
    pub(super) fn seat(&self) -> Seat<'_> {
        Seat {
            thread: self.who,
            main: self.main,
            front: self.front,
            started: &self.place.started_by,
            messages: &self.seen,
            root: self.place.root.as_deref().unwrap_or(&self.engine.host.root),
        }
    }

    pub(super) fn fire(&self, event: &Event) -> HookResult {
        self.engine.fire(&self.seat(), event)
    }

    pub(super) fn see(&mut self, messages: &[Message]) {
        let parts = self.engine.parts;
        let own = parts.agents.iter().any(|agent| !agent.hooks().is_empty());
        if own || !parts.hooks.is_empty() {
            self.seen = messages.to_vec();
        }
    }

    pub(super) fn before(&self, attempt: &Attempt) -> HookResult {
        if !self.engine.hooked("PreToolUse") {
            return HookResult::default();
        }
        let past = held(self.engine.gate).past();
        self.fire(&Event::PreToolUse {
            attempt,
            past: &past,
        })
    }

    pub(super) fn tell(&mut self, attempt: &Attempt, context: Option<String>) {
        if let Some(context) = context {
            let call = (attempt.tool.to_string(), attempt.args.to_json());
            self.told.push((call.0, call.1, context));
        }
    }

    pub(super) fn told(&mut self, past: &Past) -> Option<String> {
        let found = self
            .told
            .iter()
            .position(|(tool, args, _)| *tool == past.tool && *args == past.args)?;
        Some(self.told.remove(found).2)
    }

    pub(super) fn sent_back(&mut self, answer: &str) -> Option<String> {
        let back = self.engine.sent_back(&self.seat(), answer, &self.sent_back);
        if back.is_empty() {
            return None;
        }
        let (names, reasons): (Vec<String>, Vec<String>) = back.into_iter().unzip();
        self.sent_back.extend(names);
        Some(reasons.join("\n\n"))
    }
}

pub(super) fn rewritten_again(tool: &str) -> String {
    format!(
        "a PreToolUse hook changed the arguments of {tool} after they had already been changed; a call's arguments may change once, so make the hooks agree on one change"
    )
}

pub(super) fn lifted(decision: Decision, hooked: &HookResult) -> Decision {
    match (decision, &hooked.confirm) {
        (Decision::Deny(reason), _) => Decision::Deny(reason),
        (Decision::Confirm(reason), _) => Decision::Confirm(reason),
        (_, Some(reason)) => Decision::Confirm(reason.clone()),
        (Decision::Ask, None) if hooked.allow => Decision::Allow,
        (decision, None) => decision,
    }
}
