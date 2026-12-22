use crate::board::Board;
use crate::card::Card;
use crate::dialogs::message;
use crate::exits::quieted;
use crate::machine::now;
use crate::routes::{Call, Told, refuse};
use crate::runner::Runner;
use crate::tally;
use crate::value::{cut, figure, list, object, string, text, whole};
use crate::web::asked;
use json::Value;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

const FIELD: &str = "jobs";
const MOST: usize = 20;
const COMMAND: usize = 4_000;
const NAME: usize = 200;
const PATIENCE: Duration = Duration::from_secs(5);
const RUNNING: &str = "running";
const LEFT: &str = "stopped";
const GONE: &str = "that command is no longer running";

#[derive(Default)]
pub(crate) struct Looks(Mutex<HashMap<u64, Sender<Value>>>);

impl Looks {
    fn held<T>(&self, work: impl FnOnce(&mut HashMap<u64, Sender<Value>>) -> T) -> T {
        work(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn found(&self, event: &Value) {
        let id = whole(event, "id").unwrap_or(-1);
        let waits = u64::try_from(id).ok();
        let waits = waits.and_then(|id| self.held(|all| all.remove(&id)));
        if let Some(waits) = waits {
            let _ = waits.send(event.clone());
        }
    }
}

fn runs(job: &Value) -> bool {
    text(job, "state") == RUNNING
}

fn known<'a>(card: &'a Card, id: &str) -> Option<&'a Value> {
    let jobs = list(&card.0, FIELD).iter();
    jobs.rev().find(|job| text(job, "id") == id)
}

pub fn running(card: &Card) -> usize {
    list(&card.0, FIELD).iter().filter(|job| runs(job)).count()
}

fn made(event: &Value, before: Option<&Value>) -> Value {
    let exit = whole(event, "exit");
    let state = match exit {
        None => RUNNING,
        Some(exit) if exit < 0 => LEFT,
        Some(_) => "ended",
    };
    let at = before.and_then(|job| whole(job, "at")).map(|at| at as u64);
    let mut fields = vec![
        ("id", string(text(event, "id"))),
        ("command", string(cut(text(event, "command"), COMMAND))),
        ("name", string(cut(text(event, "name"), NAME))),
        ("state", string(state)),
        ("at", figure(at.unwrap_or_else(now))),
    ];
    if let Some(exit) = exit {
        fields.push(("exit", Value::Number(exit as f64)));
        fields.push(("ended", figure(now())));
        fields.push(("tail", string(text(event, "tail"))));
        let quiet = quieted(exit, (text(event, "command"), text(event, "tail")));
        fields.extend(quiet.map(|quiet| ("quiet", string(quiet))));
    }
    object(fields)
}

pub fn told(card: &mut Card, event: &Value) {
    let id = text(event, "id");
    let mut jobs = list(&card.0, FIELD).to_vec();
    let at = jobs
        .iter()
        .rposition(|job| text(job, "id") == id && runs(job));
    let job = made(event, at.and_then(|at| jobs.get(at)));
    tally::apart(card, &job);
    match at.and_then(|at| jobs.get_mut(at)) {
        Some(before) => *before = job,
        None => jobs.push(job),
    }
    while jobs.len() > MOST {
        let ended = jobs.iter().position(|job| !runs(job)).unwrap_or(0);
        jobs.remove(ended);
    }
    card.set(FIELD, Value::Array(jobs));
}

pub fn lost(card: &mut Card) {
    if running(card) == 0 {
        return;
    }
    let each = |job: &Value| {
        let mut job = job.clone();
        if runs(&job) {
            crate::value::set(&mut job, "state", string(LEFT));
            crate::value::set(&mut job, "ended", figure(now()));
        }
        job
    };
    let jobs = list(&card.0, FIELD).iter().map(each).collect();
    card.set(FIELD, Value::Array(jobs));
}

impl Runner {
    pub(crate) fn looked(&self, id: &str, job: &str, from: Option<u64>) -> Option<Value> {
        let number = self.counter.fetch_add(1, Ordering::SeqCst);
        let (told, heard) = channel();
        self.looks.held(|all| all.insert(number, told));
        let mut line = vec![
            ("type", string("look")),
            ("id", figure(number)),
            ("job", string(job)),
        ];
        line.extend(from.map(|from| ("from", figure(from))));
        let live = self.live();
        let sent = live.get(id).is_some_and(|live| live.write(message(line)));
        drop(live);
        let found = sent.then(|| heard.recv_timeout(PATIENCE).ok()).flatten();
        self.looks.held(|all| all.remove(&number));
        found
    }

    pub(crate) fn end_job(&self, id: &str, job: &str) -> bool {
        let line = vec![("type", string("end")), ("job", string(job))];
        let live = self.live();
        live.get(id).is_some_and(|live| live.write(message(line)))
    }
}

impl Board {
    pub(crate) fn job_call(&self, call: &Call, card: &Card) -> Told {
        if call.route.starts_with("DELETE ") {
            let id = text(&call.body, "job");
            let runs = known(card, id).is_some_and(runs);
            if !runs || !self.flow.runner.end_job(call.id, id) {
                return Err(refuse(409, GONE));
            }
            return Ok(object(vec![("ok", Value::Bool(true))]));
        }
        let id = asked(call.query, "job").unwrap_or_default();
        let job = known(card, &id).ok_or_else(|| refuse(404, GONE))?;
        let from = asked(call.query, "from").and_then(|from| from.parse().ok());
        let found = self.flow.runner.looked(call.id, &id, from);
        let found = found.filter(|found| found.get("text").is_some());
        let place = |name: &'static str| {
            let at = found.as_ref().and_then(|found| whole(found, name));
            (name, Value::Number(at.unwrap_or(0) as f64))
        };
        let (kept, words) = match &found {
            Some(found) => (false, text(found, "text")),
            None => (true, text(job, "tail")),
        };
        Ok(object(vec![
            ("kept", Value::Bool(kept)),
            place("first"),
            place("from"),
            place("end"),
            ("text", string(words)),
        ]))
    }
}

#[cfg(test)]
mod tests;
