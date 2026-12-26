use crate::board::Board;
use crate::card::Card;
use crate::concluding::MISSING;
use crate::due::closing;
use crate::flow::Flow;
use crate::github;
use crate::guarding::{WORKING, free};
use crate::machine::Programs;
use crate::reviewing::{FAILED, told};
use crate::routes::{Call, Refused, Told, refuse};
use crate::showing::marked_note;
use crate::tasks::{home_of, trees_of};
use crate::trouble::open;
use crate::value::{said, text, whole};
use json::Value;
use std::path::{Path, PathBuf};

const NONE: &str = "this task has no open pull request to close";

fn conflict(why: String) -> Refused {
    Refused(409, why)
}

fn look(programs: &Programs, (path, number): (&Path, &str)) -> Result<Value, Refused> {
    github::view(programs, path, number).ok_or_else(|| {
        conflict(format!(
            "gh cannot read pull request #{number}; check gh auth status and try again"
        ))
    })
}

fn changes(seen: &Value) -> bool {
    text(seen, "state") != "MERGED" && whole(seen, "files") != Some(0)
}

fn refused(number: &str) -> Refused {
    conflict(format!(
        "pull request #{number} has changes; review them first"
    ))
}

fn empties(programs: &Programs, card: &Card) -> Result<Vec<(PathBuf, String)>, Refused> {
    if !told(card, FAILED).is_empty() {
        return Err(refuse(409, MISSING));
    }
    let mut all = Vec::new();
    for tree in trees_of(card) {
        let left = |pull: &&Value| **pull != Value::Null && text(pull, "state") != "MERGED";
        let Some(pull) = tree.get("pull").filter(left) else {
            continue;
        };
        let (path, number) = (home_of(&tree), said(pull.get("number")));
        let seen = look(programs, (&path, &number))?;
        if changes(&seen) {
            return Err(refused(&number));
        }
        if text(&seen, "state") != "MERGED" {
            all.push((path, number));
        }
    }
    match all.is_empty() {
        true => Err(refuse(409, NONE)),
        false => Ok(all),
    }
}

fn asked(programs: &Programs, what: &str, (path, number): (&Path, &str)) -> Result<(), Refused> {
    let ran = programs.run(&["gh", "pr", what, number], path);
    if ran.ok {
        return Ok(());
    }
    let told = match ran.err.trim() {
        "" => ran.out.trim(),
        err => err,
    };
    Err(conflict(format!(
        "gh pr {what} #{number} failed: {told}; check gh auth status"
    )))
}

fn close(programs: &Programs, pull: (&Path, &str)) -> Result<(), Refused> {
    let seen = look(programs, pull)?;
    if changes(&seen) {
        return Err(refused(pull.1));
    }
    if !open(&seen) {
        return Ok(());
    }
    asked(programs, "close", pull)?;
    if look(programs, pull).is_ok_and(|seen| changes(&seen)) {
        asked(programs, "reopen", pull)?;
        return Err(refused(pull.1));
    }
    Ok(())
}

impl Board {
    pub(crate) fn closed(&self, call: &Call, card: &Card) -> Told {
        free(card)?;
        let flow = &self.flow;
        let claim = flow.store.changed((call.id, false), |card| {
            free(card).map(|()| closing(card).map(|which| (which, card.clone())))
        });
        let claim = claim.transpose()?.flatten();
        let (which, card) = claim.ok_or_else(|| refuse(409, WORKING))?;
        let done = flow.closes(&card);
        flow.paid(call.id, &which);
        done?;
        self.after(call, Ok(()))
    }
}

impl Flow {
    fn closes(&self, card: &Card) -> Result<(), Refused> {
        let programs = self.programs_for(card)?;
        let all = empties(&programs, card)?;
        let mut pulls = all.iter();
        let done = pulls.try_for_each(|(path, number)| close(&programs, (path, number)));
        self.delivery.looked(self, card);
        done?;
        Ok(self.move_to(card.id(), "done")?)
    }

    pub(crate) fn closes_again(&self, id: &str, which: &str) {
        if let Ok(card) = self.card(id)
            && let Err(Refused(_, why)) = self.closes(&card)
        {
            self.store
                .change(id, |card| card.push(marked_note("fail", &why)));
        }
        self.paid(id, which);
    }
}

#[cfg(test)]
mod tests;
