use crate::card::Card;
use crate::events::Folded;
use crate::flow::Flow;
use crate::images;
use crate::machine::now;
use crate::runner::Ended;
use crate::tasks;
use crate::value::{figure, holds, list, object, string, text, whole};
pub(crate) use captured::held;
use captured::{Shelf, shelved};
pub use checked::path as plain_path;
use checked::{Capture, Cluster, Map, read};
use completing::completed;
use json::Value;
use pieces::pieces;
use std::path::Path;
use toolbox::screens::screen;

pub const TOOL: &str = "ReviewMap";
const KEY: &str = "review";

pub fn given(items: &[Value], event: &Value, name: &str) -> Option<Value> {
    if text(event, "name") != name || !holds(event.get("ok")) {
        return None;
    }
    let tool = items.iter().rev().find(|item| {
        text(item, "kind") == "tool" && text(item, "name") == name && text(item, "status") == "done"
    });
    tool.and_then(|tool| tool.get("input")).cloned()
}

pub fn heard(items: &[Value], event: &Value, folded: &mut Folded) {
    if let Some(given) = given(items, event, TOOL) {
        folded.review = Some(given);
    }
}

fn texts(all: &[String]) -> Value {
    Value::Array(all.iter().map(string).collect())
}

fn named(name: &Option<String>) -> Value {
    name.as_ref().map_or(Value::Null, string)
}

fn cluster(cluster: &Cluster, extra: Vec<(&str, Value)>) -> Value {
    let flow = |(name, steps): &(String, Vec<String>)| {
        object(vec![("name", string(name)), ("steps", texts(steps))])
    };
    let touch = |(flow, step): &(String, usize)| {
        object(vec![("flow", string(flow)), ("step", figure(*step as u64))])
    };
    let capture = |capture: &Capture| {
        object(vec![
            ("before", named(&capture.before)),
            ("after", named(&capture.after)),
            ("caption", string(&capture.caption)),
        ])
    };
    let mut fields = vec![
        ("name", string(&cluster.name)),
        ("changes", texts(&cluster.changes)),
        ("files", texts(&cluster.files)),
        (
            "flows",
            Value::Array(cluster.flows.iter().map(flow).collect()),
        ),
        (
            "touches",
            Value::Array(cluster.touches.iter().map(touch).collect()),
        ),
        (
            "captures",
            Value::Array(cluster.captures.iter().map(capture).collect()),
        ),
    ];
    fields.extend(extra);
    object(fields)
}

fn stored(card: &Card) -> Option<(Map, &Value)> {
    let kept = card.0.get(KEY).filter(|kept| holds(Some(kept)))?;
    Some((read(kept).ok()?, kept))
}

fn missing(cluster: &Cluster) -> Value {
    let owed = !cluster.uncaptured.is_empty() || cluster.files.iter().any(|file| screen(file));
    match owed && cluster.captures.is_empty() {
        true => string(&cluster.uncaptured),
        false => Value::Null,
    }
}

fn seen(each: &Cluster, stale: &[String], other: bool) -> Value {
    let extra = vec![
        ("stale", texts(stale)),
        ("other", Value::Bool(other)),
        ("uncaptured", missing(each)),
    ];
    cluster(each, extra)
}

pub fn pictures(card: &Card) -> Vec<String> {
    let Some((map, _)) = stored(card) else {
        return Vec::new();
    };
    let captures = map.clusters.iter().flat_map(|cluster| &cluster.captures);
    let sides = captures.flat_map(|capture| [&capture.before, &capture.after]);
    sides.flatten().cloned().collect()
}

pub fn recorded(
    mut map: Map,
    (diff, folders): (&str, &[String]),
    shelf: &Shelf,
) -> Result<(Value, Vec<String>), String> {
    let changed = pieces(diff);
    completed(&mut map, &changed, folders);
    let mut notes = Vec::new();
    let mut clusters = Vec::new();
    let mut start = Value::Null;
    for (index, mut each) in map.clusters.into_iter().enumerate() {
        let files = std::mem::take(&mut each.files).into_iter();
        let (inside, outside): (Vec<String>, Vec<String>) =
            files.partition(|file| changed.iter().any(|(path, _)| path == file));
        for file in outside {
            notes.push(format!(
                "The review map named {file}, which is not among the task's changes; it was left out"
            ));
        }
        if inside.is_empty() {
            continue;
        }
        if index == map.start || clusters.is_empty() {
            start = string(&each.name);
        }
        each.files = inside;
        each.captures = shelved(shelf, &each.captures, &mut notes);
        let why = vec![("uncaptured", string(&each.uncaptured))];
        clusters.push(cluster(&each, why));
    }
    if clusters.is_empty() {
        return Err("none of the files it named is among the task's changes".to_string());
    }
    let prints = changed
        .into_iter()
        .map(|(path, print)| (path, string(print)));
    let value = object(vec![
        ("at", figure(now())),
        ("start", start),
        ("clusters", Value::Array(clusters)),
        ("prints", Value::Object(prints.collect())),
    ]);
    Ok((value, notes))
}

pub fn shown(card: &Card, diff: &str) -> Value {
    let Some((map, kept)) = stored(card) else {
        return Value::Null;
    };
    let changed = pieces(diff);
    let printed = |path: &str| {
        kept.get("prints")
            .and_then(|prints| prints.get(path))
            .and_then(Value::as_str)
    };
    let mut placed: Vec<&str> = Vec::new();
    let mut clusters = Vec::new();
    let mut start = 0;
    for (index, mut each) in map.clusters.into_iter().enumerate() {
        each.files
            .retain(|file| changed.iter().any(|(path, _)| path == file));
        if each.files.is_empty() {
            continue;
        }
        let stale = changed
            .iter()
            .filter(|(path, now)| each.files.contains(path) && printed(path) != Some(now.as_str()));
        let stale: Vec<String> = stale.map(|(path, _)| path.clone()).collect();
        if index == map.start {
            start = clusters.len();
        }
        clusters.push(seen(&each, &stale, false));
        placed.extend(
            changed
                .iter()
                .map(|(path, _)| path.as_str())
                .filter(|path| each.files.iter().any(|file| file == path)),
        );
    }
    let rest: Vec<String> = changed
        .iter()
        .map(|(path, _)| path.clone())
        .filter(|path| !placed.contains(&path.as_str()))
        .collect();
    if !rest.is_empty() {
        let other = Cluster {
            files: rest,
            ..Cluster::default()
        };
        clusters.push(seen(&other, &[], true));
    }
    told((card, kept), start, clusters)
}

fn told((card, kept): (&Card, &Value), start: usize, mut clusters: Vec<Value>) -> Value {
    if clusters.is_empty() {
        return Value::Null;
    }
    picked::beside(card, (&mut clusters, start));
    let at = kept.get("at").cloned().unwrap_or(Value::Null);
    object(vec![
        ("at", at),
        ("start", figure(start as u64)),
        ("clusters", Value::Array(clusters)),
    ])
}

pub fn early(card: &Card) -> Value {
    let pull = card.0.get("pull").map_or("", |pull| text(pull, "state"));
    if pull == "MERGED" || unkept(card).is_some() {
        return Value::Null;
    }
    let Some((map, kept)) = stored(card) else {
        return Value::Null;
    };
    let clusters = map.clusters.iter().map(|each| seen(each, &[], false));
    told((card, kept), map.start, clusters.collect())
}

fn unkept(card: &Card) -> Option<&Value> {
    let mut items = card.items().iter().rev();
    let last = items.find(|item| {
        text(item, "kind") == "tool" && text(item, "name") == TOOL && text(item, "status") == "done"
    })?;
    let kept = card.0.get(KEY).and_then(|kept| whole(kept, "at"));
    let newer = kept.is_none_or(|kept| whole(last, "at").is_some_and(|at| at > kept));
    newer.then(|| last.get("input")).flatten()
}

impl Flow {
    pub(crate) fn mapped(&self, id: &str, ended: &Ended) {
        let (Some(given), Ok(card)) = (&ended.folded.review, self.card(id)) else {
            return;
        };
        let diff = tasks::changes(&self.programs, &card);
        match self.map_kept(&card, (given, &diff)) {
            Ok(notes) => notes.iter().for_each(|note| self.note(id, note)),
            Err(why) => self.note(id, &format!("The review map was not kept: {why}")),
        }
    }

    pub(crate) fn remapped(&self, card: &Card, diff: &str) -> Value {
        let given = unkept(card).filter(|_| card.is("state", "idle"));
        let found = given.map(|given| self.map_kept(card, (given, diff)));
        match found
            .and_then(Result::ok)
            .and_then(|_| self.store.get(card.id()))
        {
            Some(now) => shown(&now, diff),
            None => shown(card, diff),
        }
    }

    fn map_kept(&self, card: &Card, (given, diff): (&Value, &str)) -> Result<Vec<String>, String> {
        let trees = tasks::trees_of(card);
        let folders = trees.iter().map(|tree| tasks::prefix_of(card, tree));
        let folders: Vec<String> = folders.collect();
        let shelf = Shelf {
            root: Path::new(card.text("worktree")),
            data: &self.data,
            id: card.id(),
            random: self.random.as_ref(),
        };
        let (value, notes) = recorded(read(given)?, (diff, &folders), &shelf)?;
        let clusters = list(&value, "clusters").len().to_string();
        let before = pictures(card);
        let after = self.store.changed((card.id(), false), |card| {
            card.set(KEY, value);
            pictures(card)
        });
        let gone = before
            .into_iter()
            .filter(|name| !after.as_ref().is_some_and(|after| after.contains(name)));
        images::dropped((&self.data, card.id()), &gone.collect::<Vec<_>>());
        self.did(card.id(), "review map", &[("clusters", &clusters)]);
        Ok(notes)
    }
}

mod captured;
mod checked;
mod completing;
mod picked;
mod pieces;

#[cfg(test)]
mod tests;
