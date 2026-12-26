use super::{RUNNING, STOPPED};
use crate::board::Board;
use crate::card::Card;
use crate::dialogs::message;
use crate::rework;
use crate::routes::{Call, Told, refuse};
use crate::runner::Runner;
use crate::value::{figure, list, object, said, set, string, text, whole};
use crate::web::asked;
use json::Value;

const MISSING: &str = "no such agent in this task";
const LEFT: &str = "that agent has left; ask the main one";
const IDLE: &str = "that agent is no longer running";

pub const CARRIED: &str = "/agent";

pub fn of(item: &Value) -> bool {
    text(item, "kind") == "agent"
}

fn latest<'a>(items: &'a mut [Value], thread: &str) -> Option<&'a mut Value> {
    let mine = |item: &&mut Value| of(item) && text(item, "call") == thread;
    items.iter_mut().rev().find(mine)
}

pub fn again(items: &mut [Value], thread: &str) -> bool {
    let Some(item) = latest(items, thread) else {
        return false;
    };
    for (name, value) in [
        ("status", string(RUNNING)),
        ("at", figure(crate::machine::now())),
        ("ended", Value::Null),
        (STOPPED, Value::Null),
    ] {
        set(item, name, value);
    }
    true
}

impl Runner {
    pub(crate) fn told_agent(&self, id: &str, (thread, kind): (&str, &str), words: &str) -> bool {
        let mut line = vec![("type", string(kind)), ("thread", string(thread))];
        if !words.is_empty() {
            line.push(("text", string(words)));
        }
        let live = self.live();
        live.get(id).is_some_and(|live| live.write(message(line)))
    }

    pub(crate) fn apart(&self, live: (&str, u64), event: &Value) -> Value {
        let mut event = event.clone();
        match text(&event, "type") {
            "agent_start" => {
                let carried = self.with_live(live, |live| live.carrying.take());
                let carried = carried.flatten().as_deref() == Some(text(&event, "id"));
                self.agents.begun(live.0, &event, carried);
                set(&mut event, "carried", Value::Bool(carried));
            }
            "agent_done" => self.agents.ended(live.0, &event),
            _ => {}
        }
        event
    }

    pub(crate) fn carrying(&self, live: (&str, u64), event: &Value) {
        let known = self.with_live(live, |live| {
            live.carrying = Some(text(event, "thread").to_string());
            live.waiting += 1;
            live.idle = None;
            live.lines.push_front(CARRIED.to_string());
        });
        if known.is_some() {
            self.store.change(live.0, |card| {
                card.set("startedAt", figure(crate::machine::now()));
                card.say("state", RUNNING);
            });
            rework::departs(&self.store, &self.programs, live.0);
        }
    }
}

impl Board {
    fn agent_stopped(&self, call: &Call, card: &Card, thread: &str) -> Told {
        let runner = &self.flow.runner;
        if !runner.agents.stop((call.id, thread))
            || !runner.told_agent(call.id, (thread, "end"), "")
        {
            return Err(refuse(409, IDLE));
        }
        let waits = |item: &&Value| {
            text(item, "kind") == "ask"
                && text(item, "status") == "pending"
                && text(item, "from") == thread
        };
        for asked in list(&card.0, "items").iter().filter(waits) {
            let item = string(text(asked, "id"));
            let no = object(vec![("choice", string("no")), ("item", item)]);
            let asked = whole(asked, "asked").unwrap_or_default();
            let _ = self.flow.answer(call.person, call.id, asked, &no);
        }
        self.flow.store.change(call.id, |card| {
            card.items_with(|items| {
                if let Some(item) = latest(items, thread) {
                    set(item, STOPPED, Value::Bool(true));
                }
            });
        });
        Ok(object(vec![("ok", Value::Bool(true))]))
    }

    pub(crate) fn agent_call(&self, call: &Call, card: &Card) -> Told {
        let agents = &self.flow.runner.agents;
        if call.route.starts_with("GET ") {
            let thread = asked(call.query, "agent").unwrap_or_default();
            let from = asked(call.query, "from").and_then(|from| from.parse().ok());
            let found = agents.read((call.id, &thread), from.unwrap_or(0));
            let mut found = found.ok_or_else(|| refuse(404, MISSING))?;
            set(&mut found, "worktree", string(card.text("worktree")));
            return Ok(found);
        }
        let thread = text(&call.body, "agent");
        if agents.read((call.id, thread), u64::MAX).is_none() {
            return Err(refuse(404, MISSING));
        }
        if call.route.starts_with("DELETE ") {
            return self.agent_stopped(call, card, thread);
        }
        let words = said(call.body.get("text")).trim().to_string();
        if words.is_empty() {
            return Err(refuse(400, "write a message first"));
        }
        let runner = &self.flow.runner;
        if !agents.here((call.id, thread)) || !runner.alive(call.id) {
            return Err(refuse(409, LEFT));
        }
        agents.said((call.id, thread), call.person, &words);
        if !runner.told_agent(call.id, (thread, "tell"), &words) {
            return Err(refuse(409, LEFT));
        }
        Ok(object(vec![("ok", Value::Bool(true))]))
    }
}
