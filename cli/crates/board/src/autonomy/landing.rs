use super::{FAIL, MERGES, PULL, fits, merges, named, noted, passes, tried};
use crate::acts::MERGE;
use crate::card::Card;
use crate::due::merging;
use crate::flow::Flow;
use crate::git;
use crate::github;
use crate::machine::Programs;
use crate::merging::{Merged, Open, confirmed, every, merge};
use crate::opinion::print;
use crate::owing::{READING, owe};
use crate::reviewing::{PRINT, told};
use crate::risk;
use crate::routes::Refused;
use crate::syncing;
use crate::tasks::{self, home_of, path_of, trees_of};
use crate::trouble::{open, target};
use crate::value::{object, said, text};
use json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

type Known<'a> = Option<(&'a Open, &'a Value)>;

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
            true => merging(card),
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

    fn tells_failed(&self, id: &str, each: &Open, why: &str) {
        let words = format!("The merge waits for you, it failed on its own: {why}");
        let note = noted((FAIL, &words), MERGES, &[name(each)]);
        self.store.change(id, |card| card.push(note));
    }

    fn tells_found(&self, id: &str, each: &Open) {
        let (_, number) = each.place();
        let words = format!(
            "Pull request #{number} is already merged; the server's own try was not confirmed"
        );
        self.tells_pull(id, each, &words);
    }

    fn tells_taken(&self, id: &str, each: &Open) {
        let (_, number) = each.place();
        let words =
            format!("GitHub took pull request #{number} to merge, but did not confirm it yet");
        self.tells_pull(id, each, &words);
    }

    fn tells_pull(&self, id: &str, each: &Open, words: &str) {
        let note = noted((PULL, words), MERGES, &[name(each)]);
        self.store.change(id, |card| card.push(note));
        self.delivery.following.soon(id);
    }

    fn tells_merged(&self, id: &str, each: &Open, method: &str) {
        let line = self.store.get(id).map(|card| risk::told(&card).to_string());
        let line = line.unwrap_or_default();
        let fields = [
            ("method", method),
            ("pull", text(each.seen(), "url")),
            ("risk", &line),
        ];
        self.did(id, MERGE, &fields);
        let (_, number) = each.place();
        let words =
            format!("Pull request #{number} merged without a review, the risk is low: {line}");
        self.tells_pull(id, each, &words);
    }

    fn lands(&self, id: &str) -> Result<(), Held> {
        let card = self.card(id)?;
        let programs = self.programs_for(&card)?;
        let usual = methods(&programs, &card).ok_or(Held::Waits)?;
        let all = self.portrait(id, &programs, None)?;
        let open: Vec<&Open> = all.iter().filter(|each| each.waits()).collect();
        let methods = open.iter().map(|each| usual.get(each.place().0).copied());
        let methods: Vec<&str> = methods.collect::<Option<_>>().ok_or(Held::Waits)?;
        for (at, (each, method)) in open.iter().zip(methods).enumerate() {
            let still = |known: Known| match at {
                0 => {
                    let now = self.portrait(id, &programs, known);
                    now.is_ok_and(|now| names(&now) == names(&all))
                }
                _ => {
                    let mut left = open.iter().skip(at);
                    left.all(|each| stands(&programs, each, known))
                        && self.card(id).is_ok_and(|card| sent(&programs, &card, &all))
                        && self.allows(id)
                }
            };
            if at > 0 && !still(None) {
                return Err(Held::Waits);
            }
            let again =
                |seen: Option<&Value>| Ok(seen.is_some_and(|seen| still(Some((each, seen)))));
            match merge(&programs, (each, method), again) {
                Ok(Merged::Taken) if confirmed(&programs, each) => {
                    self.tells_merged(id, each, method);
                }
                Ok(Merged::Taken) => {
                    self.tells_taken(id, each);
                    return Err(Held::Waits);
                }
                Ok(Merged::Found) => self.tells_found(id, each),
                Ok(Merged::Other) => {
                    self.delivery.following.soon(id);
                    return Err(Held::Waits);
                }
                Err(Refused(_, why)) => {
                    self.tells_failed(id, each, &why);
                    return Err(Held::Waits);
                }
            }
        }
        Ok(())
    }

    fn portrait(&self, id: &str, programs: &Programs, known: Known) -> Result<Vec<Open>, Held> {
        let card = self.card(id)?;
        let look = |home: &Path, number: &str| looked(programs, (home, number), known);
        let all = every(&card, look)?.into_iter().map(Open::pinned);
        let all: Vec<Open> = all.collect::<Option<_>>().ok_or(Held::Waits)?;
        let mut open = all.iter().filter(|each| each.waits());
        let waiting = names(&all);
        let based = |each: &Open| text(each.seen(), "base") == each.base();
        if !all.iter().all(based) || tried(&card, &waiting) {
            return Err(Held::Waits);
        }
        if !open.all(|each| fine(programs, each, each.seen())) {
            return Err(Held::Waits);
        }
        let trees = trees_of(&card);
        let based = trees.iter().all(|tree| rebased(programs, tree, &all));
        if !based || !sent(programs, &card, &all) {
            return Err(Held::Waits);
        }
        let head = |tree: &Value| latest(tree, &all).map(|pull| text(pull, "head").to_string());
        let diff = tasks::all_changes(&self.programs, &card, head).ok_or(Held::Waits)?;
        if print(&diff) != told(&card, PRINT) {
            return Err(Held::Moved);
        }
        let ready = !waiting.is_empty() && self.allows(id);
        ready.then_some(all).ok_or(Held::Waits)
    }

    fn allows(&self, id: &str) -> bool {
        let now = self.store.get(id);
        now.is_some_and(|now| fits(&now) && self.autonomy(&now) == MERGES)
    }
}

fn methods(programs: &Programs, card: &Card) -> Option<HashMap<PathBuf, &'static str>> {
    let trees = trees_of(card);
    let waiting = trees
        .iter()
        .filter(|tree| tree.get("pull").is_some_and(open));
    let method = |tree: &Value| {
        let home = home_of(tree);
        github::usual_method(programs, &home).map(|method| (home, method))
    };
    waiting.map(method).collect()
}

fn name(each: &Open) -> String {
    named(each.place(), each.seen())
}

fn names(all: &[Open]) -> Vec<String> {
    let open = all.iter().filter(|each| each.waits());
    open.map(name).collect()
}

fn fine(programs: &Programs, each: &Open, seen: &Value) -> bool {
    passes(seen, each.base()) && each.unopposed(programs)
}

fn looked(programs: &Programs, place: (&Path, &str), known: Known) -> Option<Value> {
    match known.filter(|(each, _)| each.place() == place) {
        Some((_, seen)) => Some(seen.clone()),
        None => github::view(programs, place.0, place.1),
    }
}

fn stands(programs: &Programs, each: &Open, known: Known) -> bool {
    let seen = looked(programs, each.place(), known);
    let same = seen.filter(|seen| named(each.place(), seen) == name(each));
    same.is_some_and(|seen| fine(programs, each, &seen))
}

fn sent(programs: &Programs, card: &Card, all: &[Open]) -> bool {
    let trees = trees_of(card);
    trees.iter().all(|tree| delivered(programs, tree, all))
}

fn latest<'a>(tree: &'a Value, all: &'a [Open]) -> Option<&'a Value> {
    let pull = tree.get("pull").filter(|pull| **pull != Value::Null)?;
    let (home, number) = (home_of(tree), said(pull.get("number")));
    let same = |each: &&Open| each.place() == (home.as_path(), number.as_str());
    Some(all.iter().find(same).map_or(pull, Open::seen))
}

fn rebased(programs: &Programs, tree: &Value, all: &[Open]) -> bool {
    let waits = latest(tree, all).is_some_and(open);
    let theirs = waits && text(tree, "base").starts_with("origin/");
    !theirs || syncing::fetch(programs, &path_of(tree), target(tree)).is_ok()
}

fn delivered(programs: &Programs, tree: &Value, all: &[Open]) -> bool {
    let (path, base) = (path_of(tree), text(tree, "base"));
    let sent = match latest(tree, all) {
        None => syncing::untouched(programs, &path, base),
        Some(now) => {
            let head = text(now, "head");
            let here = !head.is_empty() && syncing::head(programs, &path) == head;
            here && (!open(now) || syncing::all_shown(programs, &path, (base, head)))
        }
    };
    sent && git::committed(programs, &path)
}
