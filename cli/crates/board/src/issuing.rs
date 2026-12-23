use crate::card::Card;
use crate::flow::Flow;
use crate::jira::Standing;
use crate::owing::{owe, step};
use crate::settings::Jira;
use crate::showing::marked_note;
use crate::value::{object, string, text};
use json::Value;

pub const ISSUE: &str = "issue";
const DONE: &str = "done";
const FRESH: &str = "new";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Started,
    Reviewed,
    Finished,
}

const STAGES: [Stage; 3] = [Stage::Started, Stage::Reviewed, Stage::Finished];

impl Stage {
    fn name(self) -> &'static str {
        match self {
            Stage::Started => "started",
            Stage::Reviewed => "reviewed",
            Stage::Finished => "finished",
        }
    }

    fn statuses(self) -> &'static [&'static str] {
        match self {
            Stage::Started => &["In Progress", "Em andamento", "Doing"],
            Stage::Reviewed => &["In Review", "Code Review", "Em revisão", "Review"],
            Stage::Finished => &["Done", "Concluído", "Closed"],
        }
    }

    fn holds(self, status: &str) -> bool {
        let status = status.trim().to_lowercase();
        let mut names = self.statuses().iter();
        names.any(|name| name.to_lowercase() == status)
    }
}

pub fn due(card: &mut Card, stage: Stage, words: Option<&str>) {
    if !card.is("source", "jira") {
        return;
    }
    let made = object(vec![
        ("stage", string(stage.name())),
        ("words", string(words.unwrap_or(""))),
        ("from", string(card.text("jiraStatus"))),
    ]);
    owe(card, ISSUE, made);
}

pub fn behind(standing: &Standing, stage: Stage, from: &str) -> bool {
    if standing.category == DONE {
        return false;
    }
    let mut known = STAGES.into_iter().rev();
    match known.find(|each| each.holds(&standing.status)) {
        Some(there) => there < stage,
        None => standing.category == FRESH || standing.status == from,
    }
}

impl Flow {
    pub(crate) fn issue_moved(&self, id: &str, again: bool) {
        let Ok(card) = self.card(id) else {
            return;
        };
        let Some(due) = step(&card, ISSUE) else {
            return;
        };
        let mut stages = STAGES.into_iter();
        let stage = stages.find(|stage| stage.name() == text(&due, "stage"));
        match (self.issues_for(&card), stage) {
            (Ok(Some(jira)), Some(stage)) => {
                if let Err(why) = self.moved(&card, &jira, (&due, stage, again)) {
                    self.untracked(id, &why);
                }
            }
            (Err(why), _) => self.untracked(id, &why),
            _ => {}
        }
        self.repaid(id, (ISSUE, text(&due, "id")));
    }

    fn untracked(&self, id: &str, why: &str) {
        self.store
            .change(id, |card| card.push(marked_note("issue", why)));
    }

    fn moved(
        &self,
        card: &Card,
        jira: &Jira,
        (due, stage, again): (&Value, Stage, bool),
    ) -> Result<(), String> {
        let (id, key, tracker) = (card.id(), card.text("key"), &self.delivery.tracker);
        let words = text(due, "words");
        let standing = match again {
            true => Some(tracker.standing(jira, key)?),
            false => None,
        };
        let told = |standing: &Standing| standing.comments.iter().any(|said| said == words);
        if !words.is_empty() && !standing.as_ref().is_some_and(told) {
            tracker.comment(jira, key, words)?;
        }
        if let Some(standing) = standing.filter(|at| !behind(at, stage, text(due, "from"))) {
            self.store.changed((id, false), |card| {
                card.say("jiraStatus", &standing.status);
            });
            return Ok(());
        }
        if let Some(status) = tracker.transition(jira, key, stage.statuses())? {
            self.did(id, "issue move", &[("issue", key), ("status", &status)]);
            self.store
                .change(id, |card| card.say("jiraStatus", &status));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
