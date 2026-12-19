use crate::workflow::call::{Call, call, definition};
use crate::workflow::carrying::Claim;
use crate::workflow::host::Host;
use crate::workflow::journal::{last, stamp};
use crate::workflow::notes;
use crate::workflow::parents::carry_parents;
use crate::workflow::trace::Parent;
use sdk::workflow::{Entry, Event, Outcome};

const OUTSIDE_TRIES: usize = 64;

pub(crate) fn carried(
    host: &Host,
    run: &str,
    first: Call,
    depth: u32,
    parent: Option<&Parent>,
) -> Result<Outcome, String> {
    let mut result = call(host, run, first, depth, parent);
    loop {
        if result.is_err() {
            host.carrying.free(run);
            return result;
        }
        if host.carrying.release(run) {
            return result;
        }
        result = call(host, run, Call::Resume, depth, parent);
    }
}

pub(crate) fn outside(
    host: &Host,
    run: &str,
    first: Call,
    cancel: bool,
) -> Result<Option<Outcome>, String> {
    if host.carrying.claim_or_poke(run, cancel) == Claim::Poked {
        return Ok(None);
    }
    let outcome = carried(host, run, first, 0, None)?;
    carry_parents(host, run, &outcome);
    Ok(Some(outcome))
}

pub(crate) fn record(host: &Host, run: &str, event: &Event) -> Result<(), String> {
    let cancel = matches!(event, Event::CancelRequested { .. });
    let asked = |entry: &Entry| matches!(entry.event, Event::CancelRequested { .. });
    for _ in 0..OUTSIDE_TRIES {
        let entries = host.journal.read(run)?;
        definition(host, run, &Call::Resume, &entries)?;
        let ended = entries.iter().any(|entry| entry.event.ends());
        if ended || (cancel && entries.iter().any(asked)) {
            return Ok(());
        }
        let end = last(&entries);
        let stamped = stamp(vec![event.clone()], end, host.clock.now_ms());
        let Err(error) = host.journal.append(run, end, &stamped) else {
            return Ok(());
        };
        if last(&host.journal.read(run)?) == end {
            return Err(error);
        }
    }
    Err(notes::advanced(run))
}

#[cfg(test)]
mod tests;
