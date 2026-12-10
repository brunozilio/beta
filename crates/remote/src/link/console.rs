use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use json::Value;

use super::Link;
use crate::value::{number, object, string};

pub enum Input {
    Choice,
    Text,
}

impl Link {
    pub fn commanding(&self) -> bool {
        self.state().commanding
    }

    pub fn handled(&self) {
        self.state().commanding = false;
    }

    pub fn panel(
        &self,
        title: &str,
        lines: &[String],
        choices: &[&str],
        input: Input,
    ) -> Option<u64> {
        if !self.commanding() {
            return None;
        }
        let waits = !choices.is_empty() || matches!(input, Input::Text);
        let lines = Value::Array(
            lines
                .iter()
                .map(|line| string(crate::value::plain(line)))
                .collect(),
        );
        let choices = Value::Array(choices.iter().map(|choice| string(*choice)).collect());
        let input = match input {
            Input::Choice => Value::Null,
            Input::Text => string("text"),
        };
        let build = |id: u64| {
            object(vec![
                ("type", string("panel")),
                ("id", number(id)),
                ("title", string(crate::value::plain(title))),
                ("lines", lines),
                ("choices", choices),
                ("input", input),
            ])
        };
        if waits {
            return self.open(build);
        }
        let state = self.state();
        state.send(None, build(0));
        None
    }

    pub fn wait_choice(&self, id: u64, choices: &[&str]) -> Option<usize> {
        let picked = self.wait_reply(id);
        self.settle(id);
        let label = picked?.into_iter().next()?;
        choices.iter().position(|choice| *choice == label)
    }

    pub fn wait_text(&self, id: u64) -> Option<String> {
        let typed = self.wait_reply(id);
        self.settle(id);
        typed?.into_iter().next()
    }

    pub fn modes(&self, names: Vec<String>, current: Arc<AtomicUsize>) {
        let mut state = self.state();
        state.modes = names;
        state.mode = Some(current);
    }

    pub(super) fn choose_mode(&self, name: &str) {
        let mut state = self.state();
        let Some(at) = state.modes.iter().position(|mode| mode == name) else {
            return;
        };
        if let Some(current) = &state.mode {
            current.store(at, Ordering::SeqCst);
        }
        state.status.mode = name.to_string();
        let status = state.status_message();
        state.send(None, status);
        state.meta();
    }

    pub(super) fn queued(&self) {
        let state = self.state();
        let items = state.inbox.iter().map(|text| string(text.as_str()));
        let message = object(vec![
            ("type", string("queue")),
            ("items", Value::Array(items.collect())),
        ]);
        state.send(None, message);
    }
}
