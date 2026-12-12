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
mod tests;
