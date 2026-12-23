use super::{
    COUNTS, DONE, FORMER, MARK, REVIEW, TREE, field, former, merged, placed, pull, returned,
};
use crate::card::Card;
use crate::concluding::MISSING;
use crate::flow::Flow;
use crate::git;
use crate::issuing::{self, Stage};
use crate::opinion::print;
use crate::owing::{FOLDER, READING, owe};
use crate::reviewing::{FAILED, clears, gated, opens, tell};
use crate::stays;
use crate::tasks::{self, path_of, trees_of};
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

pub fn settled(card: &mut Card, kept: &[String]) {
    let mark = field(&card.0, MARK);
    card.set(MARK, Value::Null);
    let mut trees = trees_of(card);
    let (mut renewed, mut dropped) = (false, false);
    for tree in &mut trees {
        let Some(former) = taken(tree) else {
            continue;
        };
        renewed = true;
        if kept.iter().any(|path| path == text(tree, "path")) {
            for name in TREE {
                set(tree, name, field(&former, name));
            }
        } else {
            dropped = true;
        }
    }
    if !renewed {
        return;
    }
    let bare = !trees.iter().any(|tree| pull(tree).is_some());
    placed(card, trees);
    if !dropped {
        for name in COUNTS {
            card.set(name, field(&mark, name));
        }
    } else if bare {
        clears(card);
    }
}

fn rests(card: &mut Card) -> bool {
    let trees = trees_of(card);
    if trees.iter().filter_map(pull).any(open) {
        return false;
    }
    if trees.iter().any(merged) {
        owe(card, FOLDER, object(Vec::new()));
    }
    true
}

impl Flow {
    fn kept(&self, card: &Card) -> (bool, Vec<String>) {
        let mark = field(&card.0, MARK);
        let same = print(&tasks::changes(&self.programs, card)) == text(&mark, "print");
        let trees = trees_of(card);
        let alike = |tree: &&Value| {
            let before = former(tree).map(|former| text(former, "print"));
            before.is_some_and(|before| before == self.printed(tree))
        };
        let paths = trees.iter().filter(alike);
        let paths = paths.map(|tree| text(tree, "path").to_string()).collect();
        (same, paths)
    }

    pub(crate) fn moved_by_hand(&self, id: &str, column: &str) -> Result<(), String> {
        let card = self.card(id)?;
        if !returned(&card) || !matches!(column, REVIEW | DONE) {
            return Ok(());
        }
        let (_, kept) = self.kept(&card);
        self.store.change(id, |card| {
            settled(card, &kept);
            if column == DONE {
                rests(card);
            }
        });
        Ok(())
    }

    pub(crate) fn returns(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        let (same, kept) = self.kept(&card);
        let from = text(&field(&card.0, MARK), "from").to_string();
        let over = self.store.change(id, |card| {
            settled(card, &kept);
            let over = same && from == DONE && rests(card);
            if over {
                stays::visited(&mut card.0);
                card.say("column", DONE);
            } else if trees_of(card).is_empty() {
                card.say("column", REVIEW);
            }
            over
        });
        if over == Some(true) {
            self.runner.close(id);
            return Ok(());
        }
        let trees = trees_of(&self.card(id)?);
        if trees.is_empty() {
            return Ok(());
        }
        if !trees.iter().any(|tree| pull(tree).is_some()) {
            return self.begin_review(id);
        }
        self.delivery.publish(self, id)?;
        self.reviewed_again(id)
    }

    fn reviewed_again(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        let programs = &self.programs_for(&card)?;
        let unopened = |tree: &Value| {
            let path = path_of(tree);
            let ahead = || git::ahead(programs, &path, text(tree, "base")) > 0;
            pull(tree).is_none() && (git::dirty(programs, &path) || ahead())
        };
        let missing = trees_of(&card).iter().any(unopened);
        self.store.change(id, |card| {
            card.say("column", REVIEW);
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
