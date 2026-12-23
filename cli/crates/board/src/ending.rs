use crate::agents::CARRIED;
use crate::card::{Card, LEFT, spoken};
use crate::dialogs::{message, said_back};
use crate::drawing;
use crate::due::owe;
use crate::events::{expire, pending_dialog};
use crate::jobs::lost;
use crate::runner::{Ended, Runner, commanded};
use crate::value::{set, string, text, whole};
use json::Value;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

const IDLE: Duration = Duration::from_secs(30 * 60);
const CLOSING: Duration = Duration::from_secs(5);
const INTERRUPTING: Duration = Duration::from_secs(8);
const STOPPING: Duration = Duration::from_secs(3);

fn replied(card: &mut Card, asked: i64, (value, closed): (Option<&Value>, bool)) -> bool {
    let found = card.items_with(|items| {
        let mut open = items
            .iter_mut()
            .filter(|item| text(item, "kind") == "dialog" && text(item, "status") == "pending");
        let Some(item) = open.find(|item| whole(item, "asked") == Some(asked)) else {
            return false;
        };
        let status = if closed { "closed" } else { "answered" };
        set(item, "status", string(status));
        if !closed {
            let said = said_back(item.get("dialog").unwrap_or(&Value::Null), value);
            set(item, "answer", string(said));
        }
        true
    });
    if found && card.is("state", "waiting") {
        card.say("state", "running");
    }
    found
}

impl Runner {
    pub fn dialog(&self, id: &str, asked: i64, (value, closed): (Option<&Value>, bool)) -> bool {
        let live = self.live();
        let Some(live) = live.get(id) else {
            return false;
        };
        if !self
            .store
            .edit(id, |card| replied(card, asked, (value, closed)))
            .unwrap_or(false)
        {
            return false;
        }
        let id_field = ("id", Value::Number(asked as f64));
        let told = match closed {
            true => ("closed", Value::Bool(true)),
            false => ("value", value.cloned().unwrap_or(Value::Null)),
        };
        live.write(message(vec![("type", string("console")), id_field, told]));
        self.store.put(id);
        true
    }

    fn ended_later(self: &Arc<Self>, id: &str, number: u64, wait: Duration, running: bool) {
        let (runner, id) = (Arc::clone(self), id.to_string());
        thread::spawn(move || {
            thread::sleep(wait);
            let pid = {
                let live = runner.live();
                let live = live.get(&id).filter(|live| live.number == number);
                live.map(|live| live.pid)
            };
            if let Some(pid) = pid.filter(|_| !running || runner.running(&id)) {
                runner.signal(pid);
            }
        });
    }

    pub fn interrupt(self: &Arc<Self>, id: &str) -> bool {
        let number = {
            let live = self.live();
            let Some(live) = live.get(id) else {
                return false;
            };
            live.write(message(vec![("type", string("interrupt"))]));
            live.number
        };
        self.ended_later(id, number, INTERRUPTING, true);
        true
    }

    pub fn close(self: &Arc<Self>, id: &str) {
        let number = self.live().get_mut(id).map(|live| {
            live.input = None;
            live.number
        });
        if let Some(number) = number {
            self.ended_later(id, number, CLOSING, false);
        }
    }

    pub fn rest(self: &Arc<Self>) {
        let at = Instant::now();
        let idle: Vec<String> = {
            let mut live = self.live();
            let due = live
                .iter_mut()
                .filter(|(_, live)| live.idle.is_some_and(|idle| idle <= at));
            due.map(|(id, live)| {
                live.idle = None;
                id.clone()
            })
            .collect()
        };
        for id in idle {
            self.close(&id);
        }
    }

    pub fn stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        let held: Vec<(String, u32)> = {
            let mut live = self.live();
            let each = live.iter_mut().map(|(id, live)| {
                live.input = None;
                (id.clone(), live.pid)
            });
            each.collect()
        };
        let state = |id: &str, name: &str| {
            let found = self.store.edit(id, |card| card.text(name).to_string());
            found.unwrap_or_default()
        };
        let planned = |id: &str| {
            let drawn = self.store.edit(id, |card| drawing::rests(card));
            state(id, "planState") == "pending" || drawn == Some(true)
        };
        self.live().retain(|id, _| !planned(id));
        let busy =
            |id: &str| matches!(state(id, "state").as_str(), "running" | "waiting") && !planned(id);
        let busy: Vec<&String> = held
            .iter()
            .map(|(id, _)| id)
            .filter(|id| busy(id))
            .collect();
        for (_, pid) in &held {
            self.signal(*pid);
        }
        let start = Instant::now();
        while !self.live().is_empty() && start.elapsed() < STOPPING {
            thread::sleep(Duration::from_millis(20));
        }
        for id in busy {
            self.store.change(id, |card| {
                card.items_with(|items| expire(items));
                card.push(spoken("error", LEFT));
                card.say("state", "failed");
            });
        }
    }

    pub(crate) fn offered(&self, event: &Value) {
        if let Some(heed) = self.heed() {
            heed.offered(event);
        }
    }

    pub(crate) fn asked(&self, id: &str, ask: &Value) -> bool {
        self.heed().is_some_and(|heed| heed.asked(id, ask))
    }

    pub(crate) fn ended(&self, (id, number): (&str, u64), ok: bool) {
        let taken = self.with_live((id, number), |live| {
            live.waiting = live.waiting.saturating_sub(1);
            live.idle = Some(Instant::now() + IDLE);
            let ended = Ended {
                folded: std::mem::take(&mut live.folded),
                ok,
                line: live.lines.pop_front().unwrap_or_default(),
            };
            (ended, live.waiting > 0)
        });
        let Some((ended, more)) = taken else {
            return;
        };
        let heed = self.heed();
        let owes = heed.as_ref().is_some_and(|heed| heed.owes());
        self.store.change(id, |card| {
            if owes {
                owe(card, &ended);
            }
            if let Some(session) = &ended.folded.session {
                card.say("session", session);
            }
            let fine = ok || (commanded(&ended.line) && ended.line != CARRIED);
            let state = match (more, fine) {
                (true, _) => "running",
                (false, true) => "idle",
                (false, false) => "failed",
            };
            card.say("state", state);
        });
        let Some(heed) = heed else {
            return;
        };
        let id = id.to_string();
        thread::spawn(move || heed.turned(&id, &ended));
    }

    pub(crate) fn gone(&self, (id, number): (&str, u64), said: &str) {
        let Some(live) = self.forget((id, number)) else {
            return;
        };
        self.agents.lost(id);
        if self.stopping.load(Ordering::SeqCst) {
            return;
        }
        let state = self.store.edit(id, |card| card.text("state").to_string());
        let state = state.unwrap_or_default();
        if !matches!(state.as_str(), "running" | "waiting") && live.waiting == 0 {
            self.store.changed((id, false), lost);
            return;
        }
        self.store.change(id, |card| {
            lost(card);
            card.push(spoken("error", said));
            card.items_with(|items| expire(items));
            card.say("state", "failed");
        });
    }

    pub(crate) fn resumed(&self, id: &str) {
        self.store.edit(id, |card| {
            if card.is("state", "waiting") && !pending_dialog(card.items()) {
                card.say("state", "running");
            }
        });
    }
}
