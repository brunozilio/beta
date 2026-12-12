use json::Value;
use sdk::front::Request;
use sdk::{Answer, Front, Question, Show, Verdict};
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
        self.outer.approve(request)
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        self.outer.ask(questions)
    }

    fn review(&self, plan: &str) -> Verdict {
        self.outer.review(plan)
    }

    fn review_pages(&self, pages: &[(String, String)]) -> Verdict {
        self.outer.review_pages(pages)
    }

    fn cancelled(&self) -> bool {
        self.outer.cancelled() || self.outer.stopped(self.id)
    }

    fn attended(&self) -> bool {
        self.outer.attended()
    }

    fn heard(&self, _id: &str) -> Vec<String> {
        if self.follows {
            self.outer.heard(self.id)
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Inner;
    use sdk::{Front, Show};
    use testkit::Screen;

    #[test]
    fn only_an_agent_thread_passes_on_its_text_and_is_stopped_by_its_id() {
        let screen = Screen::default();
        Inner::new(&screen, "title").show(&Show::Text("A title"));
        let thread = Inner::thread(&screen, "explore-1", "Look around");
        thread.show(&Show::Text("found it"));
        assert_eq!(screen.agents(), ["text:explore-1:found it"]);
        screen.stop("explore-1");
        assert!(thread.cancelled());
        assert!(!Inner::new(&screen, "Look around").cancelled());
    }
}
