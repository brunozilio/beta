use json::Value;
use sdk::Answer;
use std::sync::atomic::Ordering;

use super::Link;
use crate::value::{kind, text, whole};

const LONGEST_MESSAGE: usize = 100_000;
const LONGEST_AGENT_ID: usize = 64;

fn agent_id(text: &str) -> bool {
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    !text.is_empty() && text.len() <= LONGEST_AGENT_ID && text.chars().all(allowed)
}

pub fn answer_of(body: &Value) -> Answer {
    match text(body, "answer") {
        "yes" => Answer::Yes,
        "always" => Answer::Always,
        _ => Answer::No,
    }
}

pub fn reply_of(body: &Value) -> Option<Vec<String>> {
    let choices = body.get("choices")?.as_array()?;
    let labels: Vec<String> = choices
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    (!labels.is_empty()).then_some(labels)
}

impl Link {
    pub(super) fn receive(&self, line: &str) {
        let Ok(message) = json::parse(line) else {
            return;
        };
        match kind(&message) {
            "join" => self.join(whole(&message, "phone")),
            "leave" => {
                let mut state = self.state();
                state.watchers = state.watchers.saturating_sub(1);
            }
            "in" => {
                if let Some(body) = message.get("body") {
                    self.phone_said(body);
                }
            }
            "end" => {
                self.state().ended = true;
                self.0.interrupt.store(true, Ordering::SeqCst);
            }
            _ => return,
        }
        self.0.changed.notify_all();
    }

    fn join(&self, phone: Option<u64>) {
        let Some(phone) = phone else {
            return;
        };
        let mut state = self.state();
        state.watchers += 1;
        let hello = state.hello();
        state.send(Some(phone), hello);
    }

    fn phone_said(&self, body: &Value) {
        match kind(body) {
            "send" => {
                let words = text(body, "text").trim();
                if !words.is_empty() && words.len() <= LONGEST_MESSAGE {
                    self.state().inbox.push_back(words.to_string());
                    self.queued();
                }
            }
            "answer" | "reply" => {
                let Some(id) = whole(body, "id") else {
                    return;
                };
                let mut state = self.state();
                if state.pending.iter().any(|(open, _)| *open == id) {
                    state.answers.entry(id).or_insert_with(|| body.clone());
                }
            }
            "interrupt" => self.0.interrupt.store(true, Ordering::SeqCst),
            "mode" => self.choose_mode(text(body, "mode")),
            "stop_agent" => {
                let id = text(body, "id");
                let mut state = self.state();
                if agent_id(id) && !state.stopped.iter().any(|each| each == id) {
                    state.stopped.push(id.to_string());
                }
            }
            _ => {}
        }
    }
}
