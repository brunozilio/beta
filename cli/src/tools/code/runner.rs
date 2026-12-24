use super::node::Node;
use super::output;
use super::script::ran;
use json::Value;
use sdk::Image;
use std::collections::VecDeque;

pub(super) const BACKGROUND_MS: i64 = 2 * 3_600_000;
const MOST_IMAGES: usize = 3;

pub(super) struct Detached {
    pub(super) id: u64,
    pub(super) until_ms: i64,
}

#[derive(Default)]
pub(super) struct Runner {
    pub(super) node: Option<Node>,
    pub(super) next: u64,
    pub(super) detached: Vec<Detached>,
    pub(super) inbox: VecDeque<Value>,
    pub(super) finished: Vec<String>,
    pub(super) seen: Vec<Image>,
}

impl Runner {
    pub(super) fn see(&mut self, images: Vec<Image>) {
        self.seen.extend(images);
        let extra = self.seen.len().saturating_sub(MOST_IMAGES);
        self.seen.drain(..extra);
    }

    pub(super) fn finish(&mut self, done: &Value) {
        let id = done.get("id").and_then(Value::as_f64).unwrap_or(0.0) as u64;
        self.detached.retain(|each| each.id != id);
        let said = output::rendered(&ran(done)).0;
        self.finished
            .push(format!("Background script #{id} finished:\n{said}"));
    }

    pub(super) fn reset(&mut self) {
        self.node = None;
        self.detached.clear();
        self.inbox.clear();
        self.seen.clear();
    }

    pub(super) fn expire(&mut self, now_ms: i64) {
        if self.detached.iter().any(|each| each.until_ms <= now_ms) {
            let ids: Vec<String> = self
                .detached
                .iter()
                .map(|each| format!("#{}", each.id))
                .collect();
            self.finished.push(format!(
                "Background script {} reached its two-hour limit and was stopped; the values the scripts kept are gone.",
                ids.join(", ")
            ));
            self.reset();
        }
    }

    pub(super) fn listen(&mut self, now_ms: i64) {
        self.expire(now_ms);
        if self.detached.is_empty() {
            return;
        }
        loop {
            let Some(node) = self.node.as_mut() else {
                return;
            };
            match node.heard() {
                Ok(Some(message)) if message.get("done").is_some() => {
                    let done = message.get("done").cloned().unwrap_or(Value::Null);
                    self.finish(&done);
                }
                Ok(Some(message)) => self.inbox.push_back(message),
                Ok(None) => return,
                Err(error) => {
                    self.finished.push(format!(
                        "The script runner stopped ({error}); the background scripts and the values they kept are gone."
                    ));
                    self.reset();
                    return;
                }
            }
        }
    }

    pub(super) fn waiting(&self) -> bool {
        !self.inbox.is_empty() || !self.finished.is_empty()
    }
}
