use super::{End, Hub, Link, Seen};
use crate::spec::plain;
use crate::value::{number, object, string, text, texts};
use encoding::base64::encode;
use json::Value;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(10);
const LOOK: Duration = Duration::from_secs(1);
const PIECE: usize = 2 * 1024 * 1024;
const NAME: usize = 60;
const LACKS: usize = 200;
const KNOWS: usize = 16;
const FURTHEST: u64 = 1 << 52;

pub type Answer = (u16, Value);

fn refused(status: u16, why: &str) -> Answer {
    (status, object(vec![("error", string(why))]))
}

fn over() -> Answer {
    refused(410, "that command is over")
}

fn done() -> Answer {
    (200, object(Vec::new()))
}

fn lacks(body: &Value) -> String {
    let lacks = text(body, "lacks");
    let lacks = lacks.chars().filter(|each| !each.is_control());
    lacks.take(LACKS).collect()
}

fn knows(body: &Value) -> Vec<String> {
    let known = texts(body, "knows").into_iter();
    known.filter(|each| plain(each)).take(KNOWS).collect()
}

fn named(body: &Value) -> String {
    let name = text(body, "name");
    let name = name.chars().filter(|each| !each.is_control());
    let name: String = name.take(NAME).collect();
    match name.trim() {
        "" => "worker".to_string(),
        name => name.to_string(),
    }
}

impl Hub {
    pub fn answer(&self, what: &str, (link, asked): (&str, &Value), bytes: &[u8]) -> Answer {
        match what {
            "next" => self.next(link, asked),
            "in" => self.fed(link, asked),
            "out" => self.told(link, asked, bytes),
            "over" => self.ended(link, asked),
            _ => refused(404, "there is no such page"),
        }
    }

    pub(super) fn arrived(&self, link: &str, asked: &Value) -> bool {
        let id = text(asked, "id");
        let boot = text(asked, "boot");
        let seen = Seen {
            id: id.clone(),
            name: named(asked),
            link: link.to_string(),
            cores: number(asked, "cores"),
            memory: number(asked, "memory"),
            processor: number(asked, "processor").min(100),
            used: number(asked, "used"),
            lacks: lacks(asked),
            knows: knows(asked),
        };
        if !plain(&id) || !plain(&boot) {
            return false;
        }
        let heard = number(asked, "heard");
        let mut held = self.held();
        let known = held.links.get(&id).is_some_and(|each| each.boot == boot);
        if !known {
            held.lose(|run| run.worker == id);
            let fresh = Link {
                seen: seen.clone(),
                boot,
                gone: false,
                at: Instant::now(),
                next: heard.min(FURTHEST),
                sent: heard.min(FURTHEST),
                orders: VecDeque::new(),
            };
            held.links.insert(id.clone(), fresh);
        }
        if let Some(link) = held.links.get_mut(&id) {
            let given = heard <= link.sent;
            link.orders.retain(|(at, _)| !given || *at > heard);
            link.at = Instant::now();
            link.seen = seen;
        }
        self.wake();
        true
    }

    fn next(&self, link: &str, asked: &Value) -> Answer {
        if !self.arrived(link, asked) {
            return refused(400, "say which worker this is");
        }
        let (id, until) = (text(asked, "id"), Instant::now() + WAIT);
        let mut held = self.held();
        loop {
            let Some(link) = held.links.get_mut(&id).filter(|link| !link.gone) else {
                return refused(410, "this worker was disconnected");
            };
            if !link.orders.is_empty() || Instant::now() >= until {
                link.sent = link.next;
                return (200, object(vec![("orders", Hub::listed(link))]));
            }
            held = self.woken(held, LOOK);
        }
    }

    fn fed(&self, link: &str, asked: &Value) -> Answer {
        let (id, from) = (text(asked, "run"), number(asked, "from"));
        let until = Instant::now() + WAIT;
        let mut held = self.held();
        loop {
            if !held.owns(&id, link) {
                return over();
            }
            let Some(run) = held.runs.get_mut(&id).filter(|run| run.end.is_none()) else {
                return over();
            };
            let taken = from.saturating_sub(run.taken).min(run.input.len() as u64);
            if taken > 0 {
                run.input.drain(..taken as usize);
                run.taken += taken;
                self.wake();
            }
            if !run.input.is_empty() || run.closed || Instant::now() >= until {
                let piece = run.input.get(..PIECE).unwrap_or(&run.input);
                let whole = run.closed && piece.len() == run.input.len();
                let told = vec![
                    ("data", string(&encode(piece))),
                    ("over", Value::Bool(whole)),
                ];
                return (200, object(told));
            }
            held = self.woken(held, LOOK);
        }
    }

    fn told(&self, link: &str, asked: &Value, bytes: &[u8]) -> Answer {
        let (id, from) = (text(asked, "run"), number(asked, "from"));
        let until = Instant::now() + WAIT;
        let mut held = self.held();
        loop {
            if !held.owns(&id, link) {
                return over();
            }
            let Some(run) = held.runs.get_mut(&id).filter(|run| run.end.is_none()) else {
                return over();
            };
            if !run.crowded() {
                let known = run.given.saturating_sub(from) as usize;
                let fresh = bytes.get(known..).unwrap_or_default();
                run.output.extend_from_slice(fresh);
                run.given += fresh.len() as u64;
                self.wake();
                return done();
            }
            if Instant::now() >= until {
                return refused(503, "the server is still reading; send it again");
            }
            held = self.woken(held, LOOK);
        }
    }

    fn ended(&self, link: &str, asked: &Value) -> Answer {
        let id = text(asked, "run");
        let status = asked.get("status").and_then(Value::as_f64);
        let mut held = self.held();
        if !held.owns(&id, link) {
            return over();
        }
        if let Some(run) = held.runs.get_mut(&id) {
            run.end = run.end.or(Some(End::Status(status.unwrap_or(-1.0) as i32)));
            let worker = run.worker.clone();
            if let Some(link) = held.links.get_mut(&worker) {
                link.seen.lacks = lacks(asked);
            }
        }
        self.wake();
        done()
    }
}

impl super::Held {
    fn owns(&self, run: &str, link: &str) -> bool {
        let worker = self.runs.get(run).map(|run| &run.worker);
        let owner = worker.and_then(|worker| self.links.get(worker));
        owner.is_some_and(|owner| owner.seen.link == link)
    }
}
