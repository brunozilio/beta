use super::telling::name;
use super::{MERGES, asked, fits, merges, named, passes, tried};
use crate::card::Card;
use crate::due::{due, merging};
use crate::flow::Flow;
use crate::git;
use crate::github;
use crate::machine::Programs;
use crate::merging::{Merged, Open, confirmed, every, merge};
use crate::opinion::print;
use crate::owing::{READING, owe};
use crate::reviewing::{PRINT, told};
use crate::routes::Refused;
use crate::syncing;
use crate::tasks::{self, home_of, path_of, trees_of};
use crate::trouble::{open, target};
use crate::value::{object, said, text};
use json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

type Known<'a> = Option<(&'a Open, &'a Value)>;
type Methods = HashMap<PathBuf, &'static str>;

struct Portrait {
    all: Vec<Open>,
    read: Vec<String>,
}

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
                Err(Held::Waits) => flow.confirms(id),
            }
            Ok(())
        });
    }

    fn lands(&self, id: &str) -> Result<(), Held> {
        let card = self.card(id)?;
        let programs = self.programs_for(&card)?;
        let usual = methods(&programs, &card).ok_or(Held::Waits)?;
        let first = self.keeps_first(&card, &usual)?;
        let portrait = self.portrait(id, &programs, None)?;
        let all = &portrait.all;
        let open: Vec<&Open> = all.iter().filter(|each| each.waits()).collect();
        if open.first().is_none_or(|each| name(each) != first) {
            return Err(Held::Waits);
        }
        let methods = open.iter().map(|each| usual.get(each.place().0).copied());
        let methods: Vec<&str> = methods.collect::<Option<_>>().ok_or(Held::Waits)?;
        for (at, (each, method)) in open.iter().zip(methods).enumerate() {
            let still = |known: Known| match at {
                0 => {
                    let now = self.portrait(id, &programs, known);
                    now.is_ok_and(|now| names(&now.all) == names(all))
                }
                _ => {
                    let left = &open[at..];
                    let same = |card: Card| {
                        self.unmoved(&programs, &card, (&portrait, left))
                            && sent(&programs, &card, all)
                    };
                    left.iter().all(|each| stands(&programs, each, known))
                        && self.card(id).is_ok_and(same)
                        && self.allows(id)
                }
            };
            let again =
                |seen: Option<&Value>| Ok(seen.is_some_and(|seen| still(Some((each, seen)))));
            if at > 0 {
                self.keeps(id, (&name(each), each.place().1), method)?;
                if !still(None) {
                    return Err(Held::Waits);
                }
            }
            self.sends(id, &name(each))?;
            let merged = merge(&programs, (each, method), again).map(|merged| match merged {
                Merged::Taken => confirmed(&programs, each),
                other => other,
            });
            match merged {
                Ok(Merged::Here) => self.tells_merged(id, each, method),
                Ok(Merged::Taken) => {
                    self.tells_taken(id, each, method);
                    return Err(Held::Waits);
                }
                Ok(Merged::Found) => self.tells_found(id, each),
                Ok(Merged::Other) => {
                    self.delivery.following.soon(id);
                    return Err(Held::Waits);
                }
                Err(Refused(_, why)) => {
                    self.tells_failed(id, &name(each), &why);
                    return Err(Held::Waits);
                }
            }
        }
        Ok(())
    }

    fn keeps_first(&self, card: &Card, usual: &Methods) -> Result<String, Held> {
        let (name, number, home) = first(card).ok_or(Held::Waits)?;
        let method = usual.get(&home).ok_or(Held::Waits)?;
        self.keeps(card.id(), (&name, &number), method)?;
        Ok(name)
    }

    fn keeps(&self, id: &str, (name, number): (&str, &str), method: &str) -> Result<(), Held> {
        self.asks(id, (name, number), method).map_err(|why| {
            self.tells_failed(id, name, &why);
            Held::Waits
        })
    }

    fn sends(&self, id: &str, name: &str) -> Result<(), Held> {
        let card = self.card(id)?;
        let asked = due(&card).and_then(asked).ok_or(Held::Waits)?;
        self.marks_sent(asked).map_err(|why| {
            self.tells_failed(id, name, &why);
            Held::Waits
        })
    }

    fn unmoved(
        &self,
        programs: &Programs,
        card: &Card,
        (portrait, left): (&Portrait, &[&Open]),
    ) -> bool {
        let trees = trees_of(card);
        let same = |(tree, read): (&Value, &String)| {
            let Some(each) = left.iter().find(|each| holds(tree, each)) else {
                return true;
            };
            let head = Some(text(each.seen(), "head"));
            rebased(programs, tree)
                && tasks::changes_of(&self.programs, card, (tree, head)).as_ref() == Some(read)
        };
        trees.len() == portrait.read.len() && trees.iter().zip(&portrait.read).all(same)
    }

    fn portrait(&self, id: &str, programs: &Programs, known: Known) -> Result<Portrait, Held> {
        let card = self.card(id)?;
        let look = |home: &Path, number: &str| looked(programs, (home, number), known);
        let all = every(&card, look)?.into_iter().map(Open::pinned);
        let all: Vec<Open> = all.collect::<Option<_>>().ok_or(Held::Waits)?;
        let mut left = all.iter().filter(|each| each.waits());
        let waiting = names(&all);
        let based = |each: &Open| text(each.seen(), "base") == each.base();
        if !all.iter().all(based) || tried(&card, &waiting) {
            return Err(Held::Waits);
        }
        if !left.all(|each| fine(programs, each, each.seen())) {
            return Err(Held::Waits);
        }
        let trees = trees_of(&card);
        let waits = |tree: &&Value| latest(tree, &all).is_some_and(open);
        let based = trees
            .iter()
            .filter(waits)
            .all(|tree| rebased(programs, tree));
        if !based || !sent(programs, &card, &all) {
            return Err(Held::Waits);
        }
        let changes = |tree: &Value| {
            let head = latest(tree, &all).map(|pull| text(pull, "head"));
            tasks::changes_of(&self.programs, &card, (tree, head))
        };
        let read: Option<Vec<String>> = trees.iter().map(changes).collect();
        let read = read.ok_or(Held::Waits)?;
        if print(&read.concat()) != told(&card, PRINT) {
            return Err(Held::Moved);
        }
        let ready = !waiting.is_empty() && self.allows(id);
        ready.then_some(Portrait { all, read }).ok_or(Held::Waits)
    }

    fn allows(&self, id: &str) -> bool {
        let now = self.store.get(id);
        now.is_some_and(|now| fits(&now) && self.autonomy(&now) == MERGES)
    }
}

fn methods(programs: &Programs, card: &Card) -> Option<Methods> {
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

fn first(card: &Card) -> Option<(String, String, PathBuf)> {
    trees_of(card).iter().find_map(|tree| {
        let pull = tree.get("pull").filter(|pull| open(pull))?;
        let (number, home) = (said(pull.get("number")), home_of(tree));
        Some((named((&home, &number), pull), number, home))
    })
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
    let seen = all.iter().find(|each| holds(tree, each));
    Some(seen.map_or(pull, Open::seen))
}

fn holds(tree: &Value, each: &Open) -> bool {
    let number = said(tree.get("pull").and_then(|pull| pull.get("number")));
    each.place() == (home_of(tree).as_path(), number.as_str())
}

fn rebased(programs: &Programs, tree: &Value) -> bool {
    let theirs = text(tree, "base").starts_with("origin/");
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
