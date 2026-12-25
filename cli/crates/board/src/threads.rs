mod acts;
mod anchor;
mod edits;
mod model;
mod prompts;
mod replies;

use crate::board::Board;
use crate::card::Card;
use crate::machine::now;
use crate::people::Person;
use crate::routes::{Call, Refused, Told, refuse};
use crate::store::Store;
use crate::tasks;
use crate::value::{object, string, text, whole};
use json::Value;
use model::{Thread, read_all, values};

pub use acts::of as act;
pub use anchor::{Changed, HEAD, changed, find, matched, path_of, starts};
pub use edits::KINDS;
pub use replies::{Reply, earlier, unsettled};

pub const ROUTES: [&str; 7] = [
    "POST /api/cards/:id/threads",
    "POST /api/cards/:id/comments",
    "PATCH /api/cards/:id/comments",
    "DELETE /api/cards/:id/comments",
    "POST /api/cards/:id/reactions",
    "POST /api/cards/:id/resolve",
    "POST /api/cards/:id/notes",
];

const PATH: usize = 1_024;
const LINE: i64 = 10_000_000;
const ID: usize = 64;
const ANCHOR: &str = "send the path, the side (old or new) and the line of a changed line";
const MOVED: &str =
    "that line is not among the task's changes; reload the review and comment on a changed line";
const NAMED: &str = "name the thread and the comment";
const NOTHING: &str = "there is nothing new to send; comment on a changed line first";

fn named<'a>(body: &'a Value, name: &str) -> Result<&'a str, Refused> {
    let given = text(body, name);
    match !given.is_empty() && given.len() <= ID {
        true => Ok(given),
        false => Err(refuse(400, NAMED)),
    }
}

fn words(body: &Value) -> Result<String, Refused> {
    let given = body.get("text").and_then(Value::as_str);
    edits::plain(given.ok_or_else(|| refuse(400, edits::WORDS))?)
}

fn anchor(body: &Value) -> Result<(&str, &str, u64), Refused> {
    let path = text(body, "path");
    let side = text(body, "side");
    let line = whole(body, "line").filter(|line| (1..=LINE).contains(line));
    let fits = !path.is_empty() && path.len() <= PATH && ["old", "new"].contains(&side);
    match (fits, line) {
        (true, Some(line)) => Ok((path, side, line.unsigned_abs())),
        _ => Err(refuse(400, ANCHOR)),
    }
}

pub fn refreshed(store: &Store, id: &str, diff: &str) {
    let moved = store.edit(id, |card| {
        let mut threads = read_all(&card.0);
        let moved = anchor::anchored(&mut threads, diff);
        if moved {
            card.set("threads", values(&threads));
        }
        crate::opinion::followed(card, diff) || moved
    });
    if moved == Some(true) {
        store.changed((id, false), |_| ());
    }
}

pub fn raised(
    card: &mut Card,
    person: &Person,
    line: &Changed,
    (said, model): (&str, &str),
    at: u64,
) -> Result<String, Refused> {
    let mut threads = read_all(&card.0);
    let id = edits::open(&mut threads, person, line, edits::plain(said)?, at)?;
    let first = threads
        .last_mut()
        .and_then(|each| each.comments.first_mut());
    if let Some(first) = first {
        first.from = model.to_string();
    }
    card.set("threads", values(&threads));
    Ok(id)
}

pub fn added(card: &mut Card, person: &Person, id: &str, said: &str) -> Result<(), Refused> {
    let mut threads = read_all(&card.0);
    edits::reply(&mut threads, person, id, edits::plain(said)?, now())?;
    card.set("threads", values(&threads));
    Ok(())
}

impl Board {
    fn threaded(
        &self,
        id: &str,
        work: impl FnOnce(&mut Vec<Thread>) -> Result<(), Refused>,
    ) -> Told {
        let done = self.flow.store.edit(id, |card| {
            let mut threads = read_all(&card.0);
            work(&mut threads)?;
            card.set("threads", values(&threads));
            Ok::<(), Refused>(())
        });
        done.ok_or_else(|| refuse(404, "no such task"))??;
        self.flow.store.put(id);
        let card = self.flow.store.get(id).map(|card| card.0);
        card.ok_or_else(|| refuse(404, "no such task"))
    }

    fn opened(&self, call: &Call, card: &Card) -> Told {
        let (path, side, line) = anchor(&call.body)?;
        let said = words(&call.body)?;
        let diff = match card.text("worktree") {
            "" => String::new(),
            _ => tasks::changes(&self.flow.programs, card),
        };
        let lines = anchor::changed(&diff);
        let found = anchor::find(&lines, path, side, line).ok_or_else(|| refuse(409, MOVED))?;
        self.threaded(call.id, |threads| {
            anchor::anchored(threads, &diff);
            edits::open(threads, call.person, found, said, now()).map(|_| ())
        })
    }

    pub(crate) fn sent_threads(&self, call: &Call, card: &Card, requested: bool) -> Told {
        let threads = read_all(&card.0);
        let pending: Vec<&Thread> = threads.iter().filter(|each| each.pending()).collect();
        if pending.is_empty() {
            return Err(refuse(400, NOTHING));
        }
        let taken: Vec<(String, u64)> = pending
            .iter()
            .map(|each| (each.id.clone(), each.rev))
            .collect();
        let message = Call {
            route: "POST /api/cards/:id/message",
            id: call.id,
            query: "",
            body: object(vec![(
                "text",
                string(prompts::message(&pending, requested)),
            )]),
            person: call.person,
        };
        self.messaged(&message, card)?;
        self.threaded(call.id, |threads| {
            edits::sent(threads, &taken, now());
            Ok(())
        })
    }

    pub(crate) fn talked(&self, call: &Call, card: &Card) -> Told {
        let (body, person, at) = (&call.body, call.person, now());
        let comment = || Ok::<_, Refused>((named(body, "thread")?, named(body, "comment")?));
        match call.route {
            "POST /api/cards/:id/threads" => self.opened(call, card),
            "POST /api/cards/:id/notes" => {
                let requested = body.get("requested") == Some(&Value::Bool(true));
                self.sent_threads(call, card, requested)
            }
            "POST /api/cards/:id/comments" => {
                let (id, said) = (named(body, "thread")?, words(body)?);
                self.threaded(call.id, |threads| {
                    edits::reply(threads, person, id, said, at)
                })
            }
            "PATCH /api/cards/:id/comments" => {
                let (which, said) = (comment()?, words(body)?);
                self.threaded(call.id, |threads| {
                    edits::edit(threads, person, which, said, at)
                })
            }
            "DELETE /api/cards/:id/comments" => {
                let which = comment()?;
                self.threaded(call.id, |threads| edits::remove(threads, person, which))
            }
            "POST /api/cards/:id/reactions" => {
                let (which, kind) = (comment()?, text(body, "kind"));
                self.threaded(call.id, |threads| {
                    edits::react(threads, person, which, kind)
                })
            }
            _ => {
                let id = named(body, "thread")?;
                let resolved = body.get("resolved") != Some(&Value::Bool(false));
                self.threaded(call.id, |threads| {
                    edits::resolve(threads, person, id, resolved, at)
                })
            }
        }
    }
}

#[cfg(test)]
mod tests;
