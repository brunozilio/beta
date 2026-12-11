use super::{End, Live};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fed {
    Start {
        id: String,
        agent: String,
        label: String,
        prompt: String,
    },
    Step {
        id: String,
        step: String,
        tokens: u64,
    },
    Text {
        id: String,
        text: String,
    },
    Result {
        id: String,
        ok: bool,
        text: String,
    },
    Done {
        id: String,
        end: End,
    },
}

impl Live {
    pub fn follow(&mut self, fed: &Fed) {
        let running = |live: &Live, id: &str| live.runs.iter().any(|r| r.running() && r.id == id);
        match fed {
            Fed::Start {
                id,
                agent,
                label,
                prompt,
            } => {
                self.start(id, agent, label, prompt);
                if let Some(run) = self.runs.last_mut() {
                    run.detached = true;
                }
            }
            Fed::Step { id, step, tokens } if running(self, id) => {
                self.step(id, step);
                self.tokens(id, *tokens);
            }
            Fed::Text { id, text } if running(self, id) => self.said(id, text),
            Fed::Result { id, ok, text } if running(self, id) => self.result(id, *ok, text),
            Fed::Done { id, end } if running(self, id) => {
                self.finish(id, *end);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::{Entry, Run};

    #[test]
    fn a_background_agent_is_followed_from_its_feed_and_nothing_else_is_touched() {
        let mut live = Live::default();
        live.start("local-1", "explore", "Local", "");
        let id = "scout-1".to_string();
        live.follow(&Fed::Step {
            id: id.clone(),
            step: "early".to_string(),
            tokens: 1,
        });
        live.follow(&Fed::Start {
            id: id.clone(),
            agent: "scout".to_string(),
            label: "Look".to_string(),
            prompt: "find it".to_string(),
        });
        live.follow(&Fed::Step {
            id: id.clone(),
            step: "grep".to_string(),
            tokens: 5,
        });
        live.follow(&Fed::Done {
            id: "missing".to_string(),
            end: End::Done,
        });
        assert_eq!(live.running(), 2);
        live.follow(&Fed::Done { id, end: End::Done });
        let run = live.find(2).expect("followed");
        assert!(run.detached && !run.running());
        assert_eq!(run.entries, [Entry::Step("grep".to_string())]);
        assert!(live.find(1).is_some_and(Run::running));
    }
}
