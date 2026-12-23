use crate::begins::{Kind, Work};
use crate::card::Card;
use crate::events::Folded;
use crate::flow::Flow;
use crate::issuing::Stage;
use crate::lanes::{BUILD, PLAN};
use crate::mapping::given;
use crate::prompts::creating;
use crate::resuming::building;
use crate::runner::Ended;
use crate::starting;
use crate::tasks::trees_of;
use crate::value::{figure, list, text, whole};
use json::Value;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;
use toolbox::pieces::{self, CODE, TOOL};

const FIELD: &str = "making";
const TURNED: &str = "makingAt";
const VERB: &str = "kind";
const LONGEST: Duration = Duration::from_secs(20);
pub const NO_PULL: &str = "this task delivers a finished piece, not a change to the application";

pub fn made(card: &Card) -> Option<&'static str> {
    pieces::made(card.text(FIELD))
}

pub fn heard(items: &[Value], event: &Value, folded: &mut Folded) {
    if let Some(given) = given(items, event, TOOL) {
        folded.made = Some(given);
    }
}

fn known(kind: &str) -> Option<&'static str> {
    pieces::made(kind).or_else(|| (kind == CODE).then_some(CODE))
}

fn spoken(card: &Card) -> u64 {
    let said = card
        .items()
        .iter()
        .filter(|item| text(item, "kind") == "user");
    said.count() as u64
}

fn opened(card: &Card) -> bool {
    let there = |pull: Option<&Value>| pull.is_some_and(|pull| *pull != Value::Null);
    there(card.0.get("pull")) || trees_of(card).iter().any(|tree| there(tree.get("pull")))
}

fn other(card: &Card, given: &Value) -> Option<&'static str> {
    let kind = known(text(given, "kind"))?;
    let now = made(card).unwrap_or(CODE);
    let turned = whole(&card.0, TURNED).is_some_and(|at| at as u64 == spoken(card));
    let bare = list(given, "files").is_empty();
    (kind != now && !turned && bare && !opened(card) && !building(card)).then_some(kind)
}

fn turn(card: &mut Card, kind: &str) {
    let at = spoken(card);
    card.say(FIELD, kind);
    card.set(TURNED, figure(at));
    card.say("planState", "none");
    card.say("plan", "");
}

impl Flow {
    fn sorted(&self, id: &str) {
        let Ok(card) = self.card(id) else {
            return;
        };
        let asked = !card.text(FIELD).is_empty() || !card.text("session").is_empty();
        if asked || !matches!(card.text("column"), "backlog" | PLAN) {
            return;
        }
        let asking = self.helper((&card, VERB), self.said(&card, "")).ok();
        let told = asking.and_then(|asking| {
            self.helped(id, (asking, LONGEST), |_, result| known(text(result, VERB)))
        });
        let kind = told.flatten().unwrap_or(CODE);
        self.store.edit(id, |card| card.say(FIELD, kind));
    }

    pub(crate) fn readied(&self, id: &str) -> Result<(), String> {
        thread::scope(|scope| {
            scope.spawn(|| self.sorted(id));
            self.prepare(id)
        })?;
        self.desk(id)
    }

    fn desk(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        if made(&card).is_none() || card.text("worktree").is_empty() {
            return Ok(());
        }
        let folder = Path::new(card.text("worktree")).join(pieces::FOLDER);
        fs::create_dir_all(&folder)
            .map_err(|error| format!("cannot create {}: {error}", folder.display()))
    }

    pub(crate) fn creates(&self, id: &str, said: &str) {
        if let Err(why) = self.desk(id) {
            return self.fail(id, &why);
        }
        let project = self.store.get(id).and_then(|card| self.projects.of(&card));
        self.begins(id, Kind::Build, |card| {
            starting::begun(card);
            card.say("column", BUILD);
            card.say("planState", "none");
            Work::new(Kind::Build, creating(card, said, project.as_ref()))
        });
        self.tracked(id, Stage::Started);
    }

    pub(crate) fn resorted(&self, id: &str, ended: &Ended) -> bool {
        let Some(given) = &ended.folded.made else {
            return false;
        };
        let turned = self.store.change(id, |card| {
            let kind = other(card, given)?;
            turn(card, kind);
            Some(kind)
        });
        match turned.flatten() {
            None => return false,
            Some(CODE) => self.start(id, (String::new(), true)),
            Some(_) => self.creates(id, ""),
        }
        true
    }

    pub(crate) fn presented(&self, card: &Card) {
        if card.is("column", BUILD) && !shelf::rounds(card).is_empty() {
            self.store
                .change(card.id(), |card| card.say("column", "review"));
        }
    }
}

mod serving;
mod shelf;

pub use shelf::forget;

#[cfg(test)]
mod tests;
