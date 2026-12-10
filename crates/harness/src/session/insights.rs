use super::Session;
use super::naming::spoken;
use crate::engine::{Engine, Quick, user};
use sdk::Block;

const SEEN_CHARS: usize = 24_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insight {
    pub tag: String,
    pub learn: String,
    pub explain: String,
}

#[derive(Debug, Default)]
pub(super) struct Insights {
    pub(super) offered: Vec<String>,
    pub(super) known: Vec<String>,
    pub(super) last: Option<Insight>,
}

pub(super) fn insight_of(reply: &str) -> Option<Insight> {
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

impl Session<'_> {
    pub fn insightful(&self) -> bool {
        self.saved.insights
    }

    pub fn set_insightful(&mut self, on: bool) -> Result<(), String> {
        self.saved.insights = on;
        self.save()
    }

    pub fn last_insight(&self) -> Option<&Insight> {
        self.insights.last.as_ref()
    }

    pub fn understood(&mut self) -> Option<String> {
        let learn = self.insights.last.take()?.learn;
        self.insights.known.push(learn.clone());
        Some(learn)
    }

    pub fn insight(&mut self) -> Result<Option<Insight>, String> {
        if self.messages.is_empty() {
            return Ok(None);
        }
        let seen = format!(
            "These were the last suggestions offered; skip them:\n{}\n\nThe person said they already understand these; never offer them:\n{}\n\n<session>\n{}\n</session>",
            listed(&self.insights.offered),
            listed(&self.insights.known),
            spoken(&self.messages, SEEN_CHARS)
        );
        let quick = |engine: &Engine| {
            engine.once(Quick {
                tier: None,
                system: engine.parts.prompts.observer,
                messages: vec![user(vec![Block::Text(seen.clone())])],
                label: "insight",
            })
        };
        let reply = self.with_engine(quick).map_err(|refusal| refusal.message)?;
        let found = insight_of(&reply.map_err(|refusal| refusal.message)?);
        if let Some(insight) = &found {
            self.insights.offered.push(insight.learn.clone());
            self.insights.last = Some(insight.clone());
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::insight_of;

    #[test]
    fn an_insight_needs_a_learn_line_a_known_tag_and_an_explanation() {
        let said = "learn: The proxy only covers sign-in, not the refresh.\ntag: Heads up\nexplain:\n**Refresh skips the proxy**\nThe token refresh goes straight out.";
        let found = insight_of(said).unwrap();
        assert_eq!(found.tag, "Heads up");
        assert!(found.learn.starts_with("The proxy"));
        assert!(found.explain.starts_with("**Refresh skips the proxy**"));
        assert_eq!(insight_of("learn: none"), None);
        assert_eq!(insight_of(&said.replace("Heads up", "FYI")), None);
    }
}
