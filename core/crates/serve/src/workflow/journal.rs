use crate::workflow::link::{Link, failed, refused, shape};
use json::Value;
use sdk::workflow::fields::{string, unsigned};
use sdk::workflow::{Entry, Journal};
use wire::peer::Fault;
use wire::workflow::codec::{Wire, put};

pub(crate) const CONFLICT: &str = "conflict";

pub(crate) struct RemoteJournal {
    pub(crate) link: Link,
}

impl Journal for RemoteJournal {
    fn read(&self, run: &str) -> Result<Vec<Entry>, String> {
        let entries = self.link.ask("journal.read", vec![("run", string(run))])?;
        let entries =
            Vec::<Entry>::take(&entries).map_err(|error| shape("journal.read", &error))?;
        numbered(run, &entries)?;
        Ok(entries)
    }

    fn append(&self, run: &str, expected: u64, entries: &[Entry]) -> Result<(), String> {
        let params = vec![
            ("run", string(run)),
            ("expected", unsigned(expected)),
            ("entries", put(&entries.to_vec())),
        ];
        let method = "journal.append";
        let refuse = |asked: &str, _: &Value| refused(asked, method);
        let answered = self
            .link
            .call(method, sdk::workflow::fields::object(params), &refuse);
        match answered {
            Ok(_) => Ok(()),
            Err(fault) if conflict(&fault) => Err(format!(
                "the journal of {run} no longer ends at {expected}; another worker appended to it"
            )),
            Err(fault) => Err(failed(method, &fault)),
        }
    }
}

fn conflict(fault: &Fault) -> bool {
    let kind = fault.data.get("kind").and_then(Value::as_str);
    kind == Some(CONFLICT)
}

fn numbered(run: &str, entries: &[Entry]) -> Result<(), String> {
    let counted = entries.iter().zip(1u64..);
    match counted.into_iter().find(|(entry, seq)| entry.seq != *seq) {
        Some((entry, seq)) => Err(format!(
            "the channel's journal of {run} holds the entry {} where {seq} belongs; a journal answers its entries in order, numbered from 1 without gaps",
            entry.seq
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
