use super::{asked, spoken};
use harness::Session;

const SEEN_CHARS: usize = 24_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insight {
    pub tag: String,
    pub learn: String,
    pub explain: String,
}

#[derive(Debug, Default)]
pub struct Insights {
    offered: Vec<String>,
    known: Vec<String>,
    last: Option<Insight>,
}

fn insight_of(reply: &str) -> Option<Insight> {
    let reply = reply.trim();
    let learn = reply
        .lines()
        .find_map(|line| line.trim().strip_prefix("learn:"))?
        .trim();
    let tag = reply
        .lines()
        .find_map(|line| line.trim().strip_prefix("tag:"))?
        .trim();
    let (_, explain) = reply.split_once("explain:")?;
    let known_tag = tag == "You should know" || tag == "Heads up";
    let worth = !learn.is_empty() && learn != "none" && known_tag && !explain.trim().is_empty();
    worth.then(|| Insight {
        tag: tag.to_string(),
        learn: learn.to_string(),
        explain: explain.trim().to_string(),
    })
}

fn listed(items: &[String]) -> String {
    if items.is_empty() {
        return "(nothing yet)".to_string();
    }
    let lines: Vec<String> = items.iter().map(|item| format!("- {item}")).collect();
    lines.join("\n")
}

impl Insights {
    pub fn last(&self) -> Option<&Insight> {
        self.last.as_ref()
    }

    pub fn understood(&mut self) -> Option<String> {
        let learn = self.last.take()?.learn;
        self.known.push(learn.clone());
        Some(learn)
    }

    pub fn ask(&mut self, session: &mut Session) -> Result<Option<Insight>, String> {
        if session.messages().is_empty() {
            return Ok(None);
        }
        let seen = format!(
            "These were the last suggestions offered; skip them:\n{}\n\nThe person said they already understand these; never offer them:\n{}\n\n<session>\n{}\n</session>",
            listed(&self.offered),
            listed(&self.known),
            spoken(session.messages(), SEEN_CHARS)
        );
        let reply = asked(session, ("insight", None), builtin::prompts::OBSERVER, seen)?;
        let found = insight_of(&reply);
        if let Some(insight) = &found {
            self.offered.push(insight.learn.clone());
            self.last = Some(insight.clone());
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests;
