use crate::board::Board;
use crate::card::Card;
use crate::github;
use crate::guarding::free;
use crate::machine::Programs;
use crate::routes::{Call, Refused, Told, refuse};
use crate::tasks::{home_of, trees_of};
use crate::trouble::conflicting;
use crate::value::{said, text};
use json::Value;
use std::path::PathBuf;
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

struct Open {
    path: PathBuf,
    number: String,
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

fn opened(programs: &Programs, card: &Card) -> Result<Vec<Open>, Refused> {
    let mut open = Vec::new();
    let mut merged = String::new();
    for tree in trees_of(card) {
        let Some(pull) = tree.get("pull").filter(|pull| **pull != Value::Null) else {
            continue;
        };
        let number = said(pull.get("number"));
        let path = home_of(&tree);
        let seen = github::view(programs, &path, &number).ok_or_else(|| {
            conflict(format!(
                "gh cannot read pull request #{number}; check gh auth status and try again"
            ))
        })?;
        match mergeable(&seen, &number)? {
            true => open.push(Open { path, number }),
            false => merged = number,
        }
    }
    if open.is_empty() && !merged.is_empty() {
        let why = format!("pull request #{merged} is already merged");
        return Err(conflict(why));
    }
    if open.is_empty() {
        let why = "this task has no pull request; open one first";
        return Err(refuse(409, why));
    }
    Ok(open)
}

fn asked(programs: &Programs, open: &Open, method: &str) -> Result<(), String> {
    let how = format!("--{method}");
    let line = ["gh", "pr", "merge", &open.number, &how];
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

fn merge(programs: &Programs, open: &Open, method: &str) -> Result<(), Refused> {
    let number = &open.number;
    let mut pauses = PAUSES.into_iter();
    loop {
        let Err(told) = asked(programs, open, method) else {
            return Ok(());
        };
        let seen = github::view(programs, &open.path, number);
        if seen
            .as_ref()
            .is_some_and(|seen| text(seen, "state") == "MERGED")
        {
            return Ok(());
        }
        if !PASSING.iter().any(|sign| told.contains(sign)) {
            return Err(conflict(format!(
                "gh pr merge #{number} failed: {told}; check gh auth status"
            )));
        }
        if let Some(seen) = seen {
            mergeable(&seen, number)?;
        }
        let Some(pause) = pauses.next() else {
            let told = told.trim_end_matches('.');
            return Err(conflict(format!(
                "GitHub failed to merge pull request #{number}: {told}; try again in a minute"
            )));
        };
        thread::sleep(pause);
    }
}

impl Board {
    pub(crate) fn merged(&self, call: &Call, card: &Card) -> Told {
        free(card)?;
        let why = "pick how to merge: merge, squash or rebase";
        let method = method_of(&call.body).ok_or_else(|| refuse(400, why))?;
        let flow = &self.flow;
        let programs = flow.programs_for(card)?;
        let open = opened(&programs, card)?;
        for each in &open {
            merge(&programs, each, method)?;
        }
        let (seen, id) = (flow.clone(), call.id.to_string());
        let errand = flow.errands.begin(call.id);
        thread::spawn(move || {
            seen.delivery.following.soon(&id);
            if let Ok(card) = seen.card(&id) {
                seen.delivery.looked(&seen, &card);
            }
            drop(errand);
        });
        self.after(call, Ok(()))
    }
}

#[cfg(test)]
mod tests;
