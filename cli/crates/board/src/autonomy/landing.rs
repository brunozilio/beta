use super::{FAIL, MERGES, PULL, fits, heads, merges, noted, passes};
use crate::acts::MERGE;
use crate::card::Card;
use crate::due::claimed;
use crate::flow::Flow;
use crate::git;
use crate::machine::Programs;
use crate::merging::{Open, merge, opened};
use crate::opinion::print;
use crate::owing::{READING, owe};
use crate::reviewing::{PRINT, told};
use crate::risk;
use crate::routes::Refused;
use crate::syncing;
use crate::tasks::{self, path_of, trees_of};
use crate::trouble::open;
use crate::value::{object, said, text};
use json::Value;

enum Landed {
    Done,
    Moved,
    Waits,
}

impl Flow {
    pub(super) fn merges_alone(&self, id: &str) {
        let claim = self.store.change(id, |card| match merges(card) {
            true => claimed(card).zip(Some(heads(card))),
            false => None,
        });
        let Some((which, heads)) = claim.flatten() else {
            return;
        };
        self.background(id, move |flow, id| {
            let landed = flow.lands(id);
            flow.tells_why(id, &landed, &heads);
            flow.paid(id, &which);
            match landed {
                Ok(Landed::Done) => flow.landed(id),
                Ok(Landed::Moved) => flow.read_due(id),
                Ok(Landed::Waits) | Err(_) => {}
            }
            Ok(())
        });
    }

    fn tells_why(&self, id: &str, landed: &Result<Landed, Refused>, heads: &str) {
        match landed {
            Err(Refused(_, why)) => {
                let words = format!("The merge waits for you, it failed on its own: {why}");
                let note = noted((FAIL, &words), MERGES, heads);
                self.store.change(id, |card| card.push(note));
            }
            Ok(Landed::Moved) => {
                let reading = |card: &mut Card| owe(card, READING, object(Vec::new()));
                self.store.changed((id, false), reading);
            }
            Ok(Landed::Done | Landed::Waits) => {}
        }
    }

    fn tells_merged(&self, id: &str, pull: &Value, method: &str) {
        let line = self.store.get(id).map(|card| risk::told(&card).to_string());
        let line = line.unwrap_or_default();
        let fields = [
            ("method", method),
            ("pull", text(pull, "url")),
            ("risk", &line),
        ];
        self.did(id, MERGE, &fields);
        let number = said(pull.get("number"));
        let words =
            format!("Pull request #{number} merged without a review, the risk is low: {line}");
        let note = noted((PULL, &words), MERGES, text(pull, "head"));
        self.store.change(id, |card| card.push(note));
        self.delivery.following.soon(id);
    }

    fn lands(&self, id: &str) -> Result<Landed, Refused> {
        let card = self.card(id)?;
        if print(&tasks::changes(&self.programs, &card)) != told(&card, PRINT) {
            return Ok(Landed::Moved);
        }
        let programs = self.programs_for(&card)?;
        let Ok(open) = opened(&programs, &card) else {
            return Ok(Landed::Waits);
        };
        let fine = |each: &Open, seen: Option<&Value>| {
            seen.is_some_and(|seen| passes(seen, each.base())) && each.unopposed(&programs)
        };
        let open: Option<Vec<Open>> = open.into_iter().map(Open::pinned).collect();
        let ready = open.filter(|open| {
            let all = open.iter().all(|each| fine(each, Some(each.seen())));
            all && pushed(&programs, &card, open)
        });
        let Some(open) = ready else {
            return Ok(Landed::Waits);
        };
        let methods = open.iter().map(|each| each.method(&programs));
        let Some(methods) = methods.collect::<Option<Vec<_>>>() else {
            return Ok(Landed::Waits);
        };
        for (each, method) in open.iter().zip(methods) {
            let still = |seen: Option<&Value>| Ok(fine(each, seen) && self.allows(id));
            if !still(each.look(&programs).as_ref())? {
                return Ok(Landed::Waits);
            }
            merge(&programs, (each, method), still)?;
            self.tells_merged(id, each.seen(), method);
        }
        Ok(Landed::Done)
    }

    fn allows(&self, id: &str) -> bool {
        let now = self.store.get(id);
        now.is_some_and(|now| fits(&now) && self.autonomy(&now) == MERGES)
    }
}

fn pushed(programs: &Programs, card: &Card, all: &[Open]) -> bool {
    let trees = trees_of(card);
    let mut waiting = trees
        .iter()
        .filter_map(|tree| Some((tree, tree.get("pull").filter(|pull| open(pull))?)));
    waiting.all(|(tree, pull)| {
        let path = path_of(tree);
        let same = |each: &&Open| text(each.seen(), "url") == text(pull, "url");
        let head = all
            .iter()
            .find(same)
            .map_or("", |each| text(each.seen(), "head"));
        !git::dirty(programs, &path) && syncing::head(programs, &path) == head
    })
}
