use super::{FAIL, MERGES, PULL, fits, merges, named, noted, passes};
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
use crate::value::{object, said, text};
use json::Value;

enum Held {
    Moved,
    Waits,
}

impl From<Refused> for Held {
    fn from(_: Refused) -> Held {
        Held::Waits
    }
}

impl From<String> for Held {
    fn from(_: String) -> Held {
        Held::Waits
    }
}

impl Flow {
    pub(super) fn merges_alone(&self, id: &str) {
        let claim = self.store.change(id, |card| match merges(card) {
            true => claimed(card),
            false => None,
        });
        let Some(which) = claim.flatten() else {
            return;
        };
        self.background(id, move |flow, id| {
            let landed = flow.lands(id);
            if matches!(landed, Err(Held::Moved)) {
                let reading = |card: &mut Card| owe(card, READING, object(Vec::new()));
                flow.store.changed((id, false), reading);
            }
            flow.paid(id, &which);
            match landed {
                Ok(()) => flow.landed(id),
                Err(Held::Moved) => flow.read_due(id),
                Err(Held::Waits) => {}
            }
            Ok(())
        });
    }

    fn tells_failed(&self, id: &str, pull: &Value, why: &str) {
        let words = format!("The merge waits for you, it failed on its own: {why}");
        let note = noted((FAIL, &words), MERGES, &named(pull));
        self.store.change(id, |card| card.push(note));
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
        let note = noted((PULL, &words), MERGES, &named(pull));
        self.store.change(id, |card| card.push(note));
        self.delivery.following.soon(id);
    }

    fn lands(&self, id: &str) -> Result<(), Held> {
        let card = self.card(id)?;
        let programs = self.programs_for(&card)?;
        let known = opened(&programs, &card)?;
        let methods = known.iter().map(|each| each.method(&programs));
        let methods: Vec<&str> = methods.collect::<Option<_>>().ok_or(Held::Waits)?;
        let open = self.portrait(id, &programs)?;
        if names(&open) != names(&known) {
            return Err(Held::Waits);
        }
        for (at, (each, method)) in open.iter().zip(methods).enumerate() {
            let alone = |seen: Option<&Value>| {
                seen.is_some_and(|seen| fine(&programs, each, seen)) && self.allows(id)
            };
            let whole = || {
                let now = self.portrait(id, &programs);
                now.is_ok_and(|now| names(&now) == names(&open))
            };
            if at > 0 && !alone(each.look(&programs).as_ref()) {
                return Err(Held::Waits);
            }
            let again = |seen: Option<&Value>| Ok(if at > 0 { alone(seen) } else { whole() });
            if let Err(Refused(_, why)) = merge(&programs, (each, method), again) {
                self.tells_failed(id, each.seen(), &why);
                return Err(Held::Waits);
            }
            self.tells_merged(id, each.seen(), method);
        }
        Ok(())
    }

    fn portrait(&self, id: &str, programs: &Programs) -> Result<Vec<Open>, Held> {
        let card = self.card(id)?;
        let open = opened(programs, &card)?.into_iter().map(Open::pinned);
        let open: Vec<Open> = open.collect::<Option<_>>().ok_or(Held::Waits)?;
        let passed = open.iter().all(|each| fine(programs, each, each.seen()));
        let sent = trees_of(&card)
            .iter()
            .all(|tree| delivered(programs, tree, &open));
        if print(&tasks::changes(&self.programs, &card)) != told(&card, PRINT) {
            return Err(Held::Moved);
        }
        let ready = passed && sent && self.allows(id);
        ready.then_some(open).ok_or(Held::Waits)
    }

    fn allows(&self, id: &str) -> bool {
        let now = self.store.get(id);
        now.is_some_and(|now| fits(&now) && self.autonomy(&now) == MERGES)
    }
}

fn names(all: &[Open]) -> Vec<String> {
    all.iter().map(|each| named(each.seen())).collect()
}

fn fine(programs: &Programs, each: &Open, seen: &Value) -> bool {
    passes(seen, each.base()) && each.unopposed(programs)
}

fn delivered(programs: &Programs, tree: &Value, open: &[Open]) -> bool {
    let path = path_of(tree);
    let sent = match tree.get("pull").filter(|pull| **pull != Value::Null) {
        None => syncing::untouched(programs, &path, text(tree, "base")),
        Some(pull) => {
            let mut now = open.iter().map(Open::seen);
            let now = now.find(|seen| text(seen, "url") == text(pull, "url"));
            let head = text(now.unwrap_or(pull), "head");
            !head.is_empty() && syncing::head(programs, &path) == head
        }
    };
    sent && git::committed(programs, &path)
}
