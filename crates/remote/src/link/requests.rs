use json::Value;
use sdk::front::Request;
use sdk::{Answer, Question};

use super::{Link, State, inbound};
use crate::value::{number, object, string};

impl Link {
    pub(super) fn open(&self, build: impl FnOnce(u64) -> Value) -> Option<u64> {
        let mut state = self.state();
        if !state.reachable() {
            return None;
        }
        state.next += 1;
        let id = state.next;
        let message = build(id);
        state.send(None, message.clone());
        state.pending.push((id, message));
        state.meta();
        Some(id)
    }

    pub fn approve(&self, request: &Request) -> Option<u64> {
        self.open(|id| {
            object(vec![
                ("type", string("approve")),
                ("id", number(id)),
                ("tool", string(request.tool)),
                ("args", request.args.clone()),
                ("preview", request.preview.map_or(Value::Null, string)),
            ])
        })
    }

    pub fn ask(&self, question: &Question) -> Option<u64> {
        let choices = question.choices.iter().map(|(label, hint)| {
            object(vec![
                ("label", string(label.as_str())),
                ("hint", string(hint.as_str())),
            ])
        });
        let choices = Value::Array(choices.collect());
        self.open(|id| {
            object(vec![
                ("type", string("ask")),
                ("id", number(id)),
                ("text", string(question.text)),
                ("choices", choices),
                ("multi", Value::Bool(question.multi)),
            ])
        })
    }

    pub fn answer(&self, id: u64) -> Option<Answer> {
        self.state().answers.get(&id).map(inbound::answer_of)
    }

    pub fn reply(&self, id: u64) -> Option<Option<Vec<String>>> {
        self.state().answers.get(&id).map(inbound::reply_of)
    }

    pub(super) fn wait<T>(&self, mut ready: impl FnMut(&mut State) -> Option<T>, gone: T) -> T {
        let mut state = self.state();
        loop {
            if let Some(found) = ready(&mut state) {
                return found;
            }
            let deserted = state.watchers == 0 && !state.headless;
            if state.ended || state.outbox.is_none() || deserted {
                return gone;
            }
            state = self
                .0
                .changed
                .wait(state)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    pub fn wait_answer(&self, id: u64) -> Answer {
        self.wait(
            |state| state.answers.get(&id).map(inbound::answer_of),
            Answer::No,
        )
    }

    pub fn wait_reply(&self, id: u64) -> Option<Vec<String>> {
        self.wait(|state| state.answers.get(&id).map(inbound::reply_of), None)
    }

    pub fn settle(&self, id: u64) {
        let mut state = self.state();
        state.pending.retain(|(open, _)| *open != id);
        state.answers.remove(&id);
        state.send(
            None,
            object(vec![("type", string("settled")), ("id", number(id))]),
        );
    }
}
