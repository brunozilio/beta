use json::Value;
use sdk::front::Request;
use sdk::{Answer, Front, Question, Show};
use std::sync::atomic::{AtomicU64, Ordering};

const BRIEF: usize = 60;

pub struct Inner<'a> {
    outer: &'a dyn Front,
    label: &'a str,
    tokens: AtomicU64,
}

impl<'a> Inner<'a> {
    pub fn new(outer: &'a dyn Front, label: &'a str) -> Self {
        Inner {
            outer,
            label,
            tokens: AtomicU64::new(0),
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
        match event {
            Show::Call { name, args, .. } => self.outer.show(&Show::AgentStep {
                label: self.label,
                step: format!("{name} {}", brief(args)).trim(),
                tokens: self.tokens.swap(0, Ordering::SeqCst),
            }),
            Show::Usage { output, .. } => {
                self.tokens.fetch_add(*output, Ordering::SeqCst);
            }
            Show::Text(text) => self.outer.show(&Show::AgentText {
                label: self.label,
                text,
            }),
            Show::Result { ok, text, .. } => self.outer.show(&Show::AgentResult {
                label: self.label,
                ok: *ok,
                text,
            }),
            _ => {}
        }
    }

    fn approve(&self, request: &Request) -> Answer {
        self.outer.approve(request)
    }

    fn ask(&self, question: &Question) -> Option<Vec<String>> {
        self.outer.ask(question)
    }

    fn cancelled(&self) -> bool {
        self.outer.cancelled() || self.outer.stopped(self.label)
    }
}
