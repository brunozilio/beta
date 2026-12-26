use crate::board::Board;
use crate::card::Card;
use crate::due::merging;
use crate::flow::Flow;
use crate::github;
use crate::guarding::{WORKING, free};
use crate::machine::Programs;
use crate::routes::{Call, Refused, Told, refuse};
use crate::tasks::{home_of, trees_of};
use crate::trouble::open;
use crate::value::{said, whole};
use std::path::{Path, PathBuf};

const NONE: &str = "this task has no open pull request to close";

fn conflict(why: String) -> Refused {
    Refused(409, why)
}

fn empties(programs: &Programs, card: &Card) -> Result<Vec<(PathBuf, String)>, Refused> {
    let mut all = Vec::new();
    for tree in trees_of(card) {
        let Some(pull) = tree.get("pull").filter(|pull| open(pull)) else {
            continue;
        };
        let (path, number) = (home_of(&tree), said(pull.get("number")));
        let seen = github::view(programs, &path, &number).ok_or_else(|| {
            conflict(format!(
                "gh cannot read pull request #{number}; check gh auth status and try again"
            ))
        })?;
        if !open(&seen) {
            continue;
        }
        if whole(&seen, "files") != Some(0) {
            return Err(conflict(format!(
                "pull request #{number} has changes; review them first"
            )));
        }
        all.push((path, number));
    }
    match all.is_empty() {
        true => Err(refuse(409, NONE)),
        false => Ok(all),
    }
}

fn close(programs: &Programs, (path, number): (&Path, &str)) -> Result<(), Refused> {
    let ran = programs.run(&["gh", "pr", "close", number], path);
    if ran.ok {
        return Ok(());
    }
    let told = match ran.err.trim() {
        "" => ran.out.trim(),
        err => err,
    };
    Err(conflict(format!(
        "gh pr close #{number} failed: {told}; check gh auth status"
    )))
}

impl Board {
    pub(crate) fn closed(&self, call: &Call, card: &Card) -> Told {
        free(card)?;
        let flow = &self.flow;
        let claim = flow.store.changed((call.id, false), |card| {
            free(card).map(|()| merging(card).map(|which| (which, card.clone())))
        });
        let claim = claim.transpose()?.flatten();
        let (which, card) = claim.ok_or_else(|| refuse(409, WORKING))?;
        let done = flow.closes(&card);
        flow.delivery.looked(flow, &card);
        flow.paid(call.id, &which);
        done?;
        self.after(call, flow.move_to(call.id, "done"))
    }
}

impl Flow {
    fn closes(&self, card: &Card) -> Result<(), Refused> {
        let programs = self.programs_for(card)?;
        for (path, number) in &empties(&programs, card)? {
            close(&programs, (path, number))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
