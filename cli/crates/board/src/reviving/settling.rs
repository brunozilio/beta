use super::{FORMER, KEPT, NEWS, TREE, field, former, merged, outgrown, placed, pull, renewing};
use crate::card::Card;
use crate::concluding::MISSING;
use crate::flow::Flow;
use crate::git;
use crate::issuing::{self, Stage};
use crate::owing::{FOLDER, READING, owe};
use crate::reviewing::{FAILED, gated, opens, tell};
use crate::rework;
use crate::tasks::{path_of, trees_of};
use crate::trouble::open;
use crate::value::{object, set, text};
use json::Value;

fn taken(tree: &mut Value) -> Option<Value> {
    let found = former(tree).cloned()?;
    if let Value::Object(fields) = tree {
        fields.retain(|(name, _)| name != FORMER);
    }
    Some(found)
}

fn settled(card: &mut Card, same: &[String]) -> bool {
    let mut trees = trees_of(card);
    let mut grew = false;
    for tree in &mut trees {
        let Some(former) = taken(tree) else {
            continue;
        };
        if same.iter().any(|path| path == text(tree, "path")) {
            for name in TREE {
                set(tree, name, field(&former, name));
            }
        } else {
            grew = true;
        }
    }
    placed(card, &trees);
    outgrown(card);
    let before = field(&card.0, FORMER);
    card.set(FORMER, Value::Null);
    if !grew {
        for name in KEPT {
            card.set(name, field(&before, name));
        }
        card.set(NEWS, Value::Null);
    }
    grew
}

pub fn rests(card: &mut Card) -> bool {
    let trees = trees_of(card);
    let over = trees.iter().any(merged) && !trees.iter().filter_map(pull).any(open);
    if over {
        owe(card, FOLDER, object(Vec::new()));
    }
    over
}

impl Flow {
    fn untouched(&self, card: &Card) -> Vec<String> {
        let trees = trees_of(card);
        let alike = |tree: &&Value| {
            let before = former(tree).map(|former| text(former, "print"));
            before.is_some_and(|before| before == self.printed(tree))
        };
        let same = trees.iter().filter(alike);
        same.map(|tree| text(tree, "path").to_string()).collect()
    }

    pub(crate) fn settles(&self, id: &str) -> Option<bool> {
        let due = |card: &Card| renewing(card) && rework::rested(card);
        let card = self.card(id).ok().filter(due)?;
        let same = self.untouched(&card);
        let done = self.store.change(id, |card| {
            let still = due(card);
            still.then(|| settled(card, &same))
        });
        done.flatten()
    }

    pub(crate) fn moved_by_hand(&self, id: &str, column: &str) -> Result<bool, String> {
        let card = self.card(id)?;
        if !renewing(&card) || column != "done" {
            return Ok(false);
        }
        let same = self.untouched(&card);
        self.store.change(id, |card| {
            if !settled(card, &same) {
                rests(card);
            }
        });
        Ok(true)
    }

    pub(crate) fn given_back(&self, id: &str) {
        let over = self
            .store
            .change(id, |card| card.is("column", "done") && rests(card));
        if over == Some(true) {
            self.runner.close(id);
        }
    }

    pub(crate) fn grown(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        if !trees_of(&card).iter().any(|tree| pull(tree).is_some()) {
            return self.begin_review(id);
        }
        self.delivery.publish(self, id)?;
        let card = self.card(id)?;
        let programs = &self.programs_for(&card)?;
        let unopened = |tree: &Value| {
            let path = path_of(tree);
            let ahead = || git::ahead(programs, &path, text(tree, "base")) > 0;
            pull(tree).is_none() && (git::dirty(programs, &path) || ahead())
        };
        let missing = trees_of(&card).iter().any(unopened);
        self.store.change(id, |card| {
            card.say("column", "review");
            if missing {
                opens(card);
                tell(card, FAILED, MISSING);
            }
            if gated(card) {
                owe(card, READING, object(Vec::new()));
            }
            issuing::due(card, Stage::Reviewed, None);
        });
        self.issue_moved(id, true);
        Ok(())
    }
}
