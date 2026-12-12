use json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    Pending,
    Running,
    Finished,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Show<'a> {
    Text(&'a str),
    Thinking(&'a str),
    Call {
        name: &'a str,
        args: &'a Value,
        preview: Option<&'a str>,
    },
    Result {
        name: &'a str,
        ok: bool,
        text: &'a str,
        preview: Option<&'a str>,
    },
    Usage {
        input: u64,
        output: u64,
    },
    Note(&'a str),
    Running(&'a str),
    Tasks(&'a [(String, Task)]),
    AgentStart {
        id: &'a str,
        agent: &'a str,
        label: &'a str,
        args: &'a Value,
    },
    AgentStep {
        id: &'a str,
        label: &'a str,
        tool: &'a str,
        step: &'a str,
        tokens: u64,
    },
    AgentText {
        id: &'a str,
        text: &'a str,
    },
    AgentResult {
        id: &'a str,
        ok: bool,
        text: &'a str,
    },
    AgentDone {
        id: &'a str,
        label: &'a str,
        ok: bool,
        text: &'a str,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request<'a> {
    pub tool: &'a str,
    pub args: &'a Value,
    pub preview: Option<&'a str>,
    pub warning: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    Always,
    No,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question<'a> {
    pub header: &'a str,
    pub text: &'a str,
    pub choices: &'a [(String, String)],
    pub multi: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Bypass,
    Manual,
    Change(String),
    Dismissed,
}

pub const BYPASS: &str = "Yes, and switch to bypass permissions for this session";

pub const MANUAL: &str = "Yes, manually approve edits";

fn reviewed(front: &(impl Front + ?Sized), plan: &str) -> Verdict {
    let choices = [BYPASS, MANUAL].map(|label| (label.to_string(), String::new()));
    let asked = Question {
        header: "Plan",
        text: plan,
        choices: &choices,
        multi: false,
    };
    let picked = front.ask(&[asked]).unwrap_or_default();
    match picked
        .first()
        .and_then(|each| each.first())
        .map(String::as_str)
    {
        Some(BYPASS) => Verdict::Bypass,
        Some(MANUAL) => Verdict::Manual,
        Some(typed) if !typed.trim().is_empty() => Verdict::Change(typed.trim().to_string()),
        _ => Verdict::Dismissed,
    }
}

fn joined(pages: &[(String, String)]) -> String {
    pages
        .iter()
        .map(|(name, text)| match name.is_empty() {
            true => text.clone(),
            false => format!("## {name}\n\n{text}"),
        })
        .collect::<Vec<_>>()
        .join("\n\n---\n\n")
}

pub trait Front: Send + Sync {
    fn show(&self, event: &Show);

    fn approve(&self, request: &Request) -> Answer;

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>>;

    fn review(&self, plan: &str) -> Verdict {
        reviewed(self, plan)
    }

    fn review_pages(&self, pages: &[(String, String)]) -> Verdict {
        self.review(&joined(pages))
    }

    fn cancelled(&self) -> bool;

    fn attended(&self) -> bool {
        true
    }

    fn stopped(&self, _id: &str) -> bool {
        false
    }

    fn heard(&self, _id: &str) -> Vec<String> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Asked {
        picks: Option<Vec<Vec<String>>>,
        seen: Mutex<Vec<(String, usize)>>,
    }

    impl Asked {
        fn picking(pick: Option<&str>) -> Asked {
            Asked {
                picks: pick.map(|text| vec![vec![text.to_string()]]),
                seen: Mutex::new(Vec::new()),
            }
        }
    }

    impl Front for Asked {
        fn show(&self, _event: &Show) {}

        fn approve(&self, _request: &Request) -> Answer {
            Answer::No
        }

        fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
            let mut seen = self.seen.lock().unwrap();
            seen.extend(
                questions
                    .iter()
                    .map(|each| (each.text.to_string(), each.choices.len())),
            );
            self.picks.clone()
        }

        fn cancelled(&self) -> bool {
            false
        }
    }

    #[test]
    fn a_front_without_a_review_panel_asks_the_plan_as_one_question() {
        let front = Asked::picking(Some(MANUAL));
        assert_eq!(front.review("# Plan\n1. step"), Verdict::Manual);
        assert_eq!(
            front.seen.lock().unwrap().clone(),
            vec![("# Plan\n1. step".to_string(), 2)]
        );
        assert_eq!(Asked::picking(Some(BYPASS)).review("p"), Verdict::Bypass);
    }

    #[test]
    fn a_typed_answer_is_a_change_and_no_answer_dismisses_the_plan() {
        assert_eq!(
            Asked::picking(Some("  split step 2 ")).review("p"),
            Verdict::Change("split step 2".to_string())
        );
        assert_eq!(Asked::picking(None).review("p"), Verdict::Dismissed);
        assert_eq!(Asked::picking(Some(" ")).review("p"), Verdict::Dismissed);
    }
}
