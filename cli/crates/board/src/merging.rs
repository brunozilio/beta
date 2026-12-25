use crate::autonomy;
use crate::board::Board;
use crate::card::Card;
use crate::due::merging;
use crate::flow::Flow;
use crate::github;
use crate::guarding::{WORKING, free};
use crate::machine::Programs;
use crate::routes::{Call, Refused, Told, refuse};
use crate::tasks::{home_of, trees_of};
use crate::trouble::{conflicting, open, target};
use crate::value::{said, text};
use json::Value;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

pub const METHODS: [&str; 3] = ["merge", "squash", "rebase"];
const PAUSES: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(3)];
const PASSING: [&str; 5] = [
    "Something went wrong while executing your query",
    "Base branch was modified",
    "HTTP 502",
    "HTTP 503",
    "HTTP 504",
];

pub(crate) enum Merged {
    Here,
    Taken,
    Found,
    Other,
}

pub(crate) struct Open {
    path: PathBuf,
    number: String,
    base: String,
    seen: Value,
    head: String,
}

impl Open {
    pub(crate) fn pinned(self) -> Option<Open> {
        let head = text(&self.seen, "head").to_string();
        (!head.is_empty()).then_some(Open { head, ..self })
    }

    pub(crate) fn waits(&self) -> bool {
        open(&self.seen)
    }

    pub(crate) fn seen(&self) -> &Value {
        &self.seen
    }

    pub(crate) fn base(&self) -> &str {
        &self.base
    }

    pub(crate) fn place(&self) -> (&Path, &str) {
        (&self.path, &self.number)
    }

    pub(crate) fn look(&self, programs: &Programs) -> Option<Value> {
        github::view(programs, &self.path, &self.number)
    }

    pub(crate) fn unopposed(&self, programs: &Programs) -> bool {
        github::unopposed(programs, &self.path, text(&self.seen, "url"))
    }

    fn landed(&self, seen: &Value) -> Option<Merged> {
        let read = text(seen, "head") == self.head && text(seen, "base") == self.base;
        let same = self.head.is_empty() || read;
        let merged = text(seen, "state") == "MERGED";
        merged.then_some(if same { Merged::Found } else { Merged::Other })
    }

    fn allows(&self, seen: Option<&Value>) -> Result<bool, Refused> {
        seen.map_or(Ok(true), |seen| mergeable(seen, &self.number))
    }
}

pub fn method_of(body: &Value) -> Option<&'static str> {
    let wanted = text(body, "method");
    METHODS.into_iter().find(|method| *method == wanted)
}

fn conflict(why: String) -> Refused {
    Refused(409, why)
}

fn mergeable(seen: &Value, number: &str) -> Result<bool, Refused> {
    match text(seen, "state") {
        "MERGED" => return Ok(false),
        "OPEN" => {}
        _ => {
            let why = format!("pull request #{number} is closed; reopen it on GitHub first");
            return Err(conflict(why));
        }
    }
    if conflicting(seen) {
        return Err(conflict(format!(
            "pull request #{number} conflicts with its base; resolve the conflict first"
        )));
    }
    match text(seen, "checks") {
        "failing" => Err(conflict(format!(
            "the checks of pull request #{number} are failing; fix them before merging"
        ))),
        "pending" => Err(conflict(format!(
            "the checks of pull request #{number} are still running; wait for them to pass"
        ))),
        _ => Ok(true),
    }
}

pub(crate) fn every(
    card: &Card,
    look: impl Fn(&Path, &str) -> Option<Value>,
) -> Result<Vec<Open>, Refused> {
    let mut all = Vec::new();
    for tree in trees_of(card) {
        let Some(pull) = tree.get("pull").filter(|pull| **pull != Value::Null) else {
            continue;
        };
        let number = said(pull.get("number"));
        let path = home_of(&tree);
        let seen = look(&path, &number).ok_or_else(|| {
            conflict(format!(
                "gh cannot read pull request #{number}; check gh auth status and try again"
            ))
        })?;
        mergeable(&seen, &number)?;
        all.push(Open {
            path,
            number,
            base: target(&tree).to_string(),
            seen,
            head: String::new(),
        });
    }
    Ok(all)
}

fn opened(card: &Card, look: impl Fn(&Path, &str) -> Option<Value>) -> Result<Vec<Open>, Refused> {
    let all = every(card, look)?.into_iter();
    let (open, merged): (Vec<Open>, Vec<Open>) = all.partition(Open::waits);
    match merged.last() {
        _ if !open.is_empty() => Ok(open),
        Some(Open { number, .. }) => Err(conflict(format!(
            "pull request #{number} is already merged"
        ))),
        None => {
            let why = "this task has no pull request; open one first";
            Err(refuse(409, why))
        }
    }
}

fn asked(programs: &Programs, open: &Open, method: &str) -> Result<(), String> {
    let how = format!("--{method}");
    let mut line = vec!["gh", "pr", "merge", &open.number, &how];
    if !open.head.is_empty() {
        line.extend(["--match-head-commit", &open.head]);
    }
    let ran = programs.run(&line, &open.path);
    if ran.ok {
        return Ok(());
    }
    let told = match ran.err.trim() {
        "" => ran.out.trim(),
        err => err,
    };
    Err(told.to_string())
}

pub(crate) fn merge(
    programs: &Programs,
    (open, method): (&Open, &str),
    again: impl Fn(Option<&Value>) -> Result<bool, Refused>,
) -> Result<Merged, Refused> {
    let number = &open.number;
    let mut pauses = PAUSES.into_iter();
    loop {
        let Err(told) = asked(programs, open, method) else {
            return Ok(Merged::Taken);
        };
        let passing = PASSING.iter().any(|sign| told.contains(sign));
        let pause = pauses.next().filter(|_| passing);
        if let Some(pause) = pause {
            thread::sleep(pause);
        }
        let seen = open.look(programs);
        if let Some(merged) = seen.as_ref().and_then(|seen| open.landed(seen)) {
            return Ok(merged);
        }
        if !passing {
            return Err(conflict(format!(
                "gh pr merge #{number} failed: {told}; check gh auth status"
            )));
        }
        if pause.is_none() || !again(seen.as_ref())? {
            let told = told.trim_end_matches('.');
            return Err(conflict(format!(
                "GitHub failed to merge pull request #{number}: {told}; try again in a minute"
            )));
        }
    }
}

pub(crate) fn confirmed(programs: &Programs, open: &Open) -> Merged {
    let merged = || open.look(programs).and_then(|seen| open.landed(&seen));
    let later = |pause: Duration| {
        thread::sleep(pause);
        merged()
    };
    match merged().or_else(|| PAUSES.into_iter().find_map(later)) {
        Some(Merged::Found) => Merged::Here,
        Some(other) => other,
        None => Merged::Taken,
    }
}

impl Board {
    pub(crate) fn merged(&self, call: &Call, card: &Card) -> Told {
        free(card)?;
        let why = "pick how to merge: merge, squash or rebase";
        let method = method_of(&call.body).ok_or_else(|| refuse(400, why))?;
        let flow = &self.flow;
        let claim = flow.store.changed((call.id, false), |card| {
            free(card).map(|()| merging(card).map(|which| (which, card.clone())))
        });
        let claim = claim.transpose()?.flatten();
        let (which, card) = claim.ok_or_else(|| refuse(409, WORKING))?;
        let done = flow.merges_by_hand(&card, method);
        flow.paid(call.id, &which);
        if done.is_err() {
            flow.confirms(call.id);
        }
        done?;
        flow.background(call.id, |flow, id| {
            flow.landed(id);
            Ok(())
        });
        self.after(call, Ok(()))
    }
}

impl Flow {
    fn merges_by_hand(&self, card: &Card, method: &str) -> Result<(), Refused> {
        let programs = self.programs_for(card)?;
        let look = |path: &Path, number: &str| github::view(&programs, path, number);
        for each in &opened(card, look)? {
            let merged = merge(&programs, (each, method), |seen| each.allows(seen))?;
            if matches!(merged, Merged::Taken) {
                self.assumed(card.id(), each);
            }
        }
        Ok(())
    }

    pub(crate) fn lands_again(&self, id: &str, due: &Value) {
        if let Some(asked) = autonomy::asked(due).filter(|asked| self.sent(asked)) {
            self.tells_cut(id, asked);
        }
        self.paid(id, text(due, "id"));
        self.landed(id);
    }

    pub(crate) fn landed(&self, id: &str) {
        self.delivery.following.soon(id);
        if let Ok(card) = self.card(id) {
            self.delivery.looked(self, &card);
            self.confirms(id);
        }
    }
}

#[cfg(test)]
mod tests;
