use json::Value;
use sdk::front::Request;
use sdk::{Answer, Front, Question, Show};
use std::sync::atomic::{AtomicU64, Ordering};

const BRIEF: usize = 60;

pub struct Inner<'a> {
    outer: &'a dyn Front,
    id: &'a str,
    label: &'a str,
    follows: bool,
    tokens: AtomicU64,
}

impl<'a> Inner<'a> {
    pub fn new(outer: &'a dyn Front, label: &'a str) -> Self {
        Inner {
            outer,
            id: label,
            label,
            follows: false,
            tokens: AtomicU64::new(0),
        }
    }

    pub fn thread(outer: &'a dyn Front, id: &'a str, label: &'a str) -> Self {
        Inner {
            follows: true,
            id,
            ..Inner::new(outer, label)
        }
    }
}

fn brief(args: &Value) -> String {
    let fields = args.as_object().unwrap_or_default();
    let first = fields
        .iter()
        .find_map(|(_, value)| value.as_str())
        .unwrap_or_default();
    first
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(BRIEF)
        .collect()
}

impl Front for Inner<'_> {
    fn show(&self, event: &Show) {
        if self.follows {
            self.outer.within(self.id, event);
        }
        match event {
            Show::Call { name, args, .. } => self.outer.show(&Show::AgentStep {
                id: self.id,
                label: self.label,
                tool: name,
                step: format!("{name} {}", brief(args)).trim(),
                tokens: self.tokens.swap(0, Ordering::SeqCst),
            }),
            Show::Usage { output, .. } => {
                self.tokens.fetch_add(*output, Ordering::SeqCst);
            }
            Show::Text(text) if self.follows => {
                self.outer.show(&Show::AgentText { id: self.id, text })
            }
            Show::Result { ok, text, .. } if self.follows => {
                self.outer.show(&Show::AgentResult {
                    id: self.id,
                    ok: *ok,
                    text,
                });
            }
            _ => {}
        }
    }

    fn approve(&self, request: &Request) -> Answer {
        self.outer.approve(&Request {
            from: request.from.or(Some(self.id)),
            ..request.clone()
        })
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        self.outer.ask(questions)
    }

    fn ask_from(&self, tool: &str, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        self.outer.ask_from(tool, questions)
    }

    fn cancelled(&self) -> bool {
        self.outer.cancelled() || self.outer.stopped(self.id)
    }

    fn attended(&self) -> bool {
        self.outer.attended()
    }

    fn heard(&self, _id: &str) -> Option<String> {
        if self.follows {
            self.outer.heard(self.id)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;
