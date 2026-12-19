use crate::workflow::call::Call;
use crate::workflow::carry::carried;
use crate::workflow::carrying::Claim;
use crate::workflow::children::MAX_DEPTH;
use crate::workflow::host::Host;
use crate::workflow::notes;
use sdk::workflow::{Event, Outcome};

pub(crate) fn carry_parents(host: &Host, run: &str, outcome: &Outcome) {
    if matches!(outcome, Outcome::Parked { .. }) {
        return;
    }
    let mut child = run.to_string();
    for _ in 0..MAX_DEPTH {
        let parent = match waiting(host, &child) {
            Ok(Some(parent)) => parent,
            Ok(None) => return,
            Err(error) => return host.notes.note(&child, &notes::parent_lost(&child, &error)),
        };
        if host.carrying.claim_or_poke(&parent, false) == Claim::Poked {
            return;
        }
        let outcome = match carried(host, &parent, Call::Resume, 0, None) {
            Ok(outcome) => outcome,
            Err(error) => {
                return host
                    .notes
                    .note(&parent, &notes::parent_lost(&child, &error));
            }
        };
        host.notes.carried(&parent, &outcome);
        if matches!(outcome, Outcome::Parked { .. }) {
            return;
        }
        child = parent;
    }
}

fn waiting(host: &Host, child: &str) -> Result<Option<String>, String> {
    let Some((parent, _)) = child.rsplit_once('/') else {
        return Ok(None);
    };
    let entries = host.journal.read(parent)?;
    let owns = entries
        .iter()
        .any(|entry| matches!(&entry.event, Event::ChildStarted { run, .. } if run == child));
    let ended = entries.iter().any(|entry| entry.event.ends());
    Ok((owns && !ended).then(|| parent.to_string()))
}

#[cfg(test)]
mod tests;
