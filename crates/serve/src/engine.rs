use crate::agent_calls;
use crate::calls;
use crate::declare;
use crate::hello::{Hello, welcome};
use crate::link::Link;
use crate::machine::Machine;
use crate::opened::{Opened, Setup, Worker};
use crate::spans;
use crate::steering::Steering;
use json::Value;
use runtime::held;
use sdk::{Span, Tracer};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use telemetry::Exporter;
use wire::peer::{Answer, Asked, Fault, Handler, Peer};

pub(crate) struct Engine {
    pub(crate) machine: Arc<Machine>,
    pub(crate) peer: OnceLock<Weak<Peer>>,
    hello: Mutex<Option<Hello>>,
    sessions: Mutex<HashMap<String, Arc<Opened>>>,
    loose: Mutex<Vec<Span>>,
}

const UNKNOWN: &str = "the engine answers hello, session.open, session.send, session.wake, session.fire, session.messages, session.metadata, session.add_folder, session.spend, session.run_agent, session.assign, session.continue_agent, session.threads, session.skill, session.set_task, session.set_agent and session.close";

impl Engine {
    pub(crate) fn new(machine: Arc<Machine>) -> Engine {
        Engine {
            machine,
            peer: OnceLock::new(),
            hello: Mutex::new(None),
            sessions: Mutex::new(HashMap::new()),
            loose: Mutex::new(Vec::new()),
        }
    }

    fn greeted(&self) -> Result<Hello, Fault> {
        held(&self.hello).clone().ok_or_else(|| {
            Fault::from("say hello first, with the protocol and the events the channel listens to")
        })
    }

    fn hello(&self, params: &Value) -> Answer {
        let hello = Hello::take(params)?;
        *held(&self.hello) = Some(hello);
        Ok(welcome(&self.machine))
    }

    fn open(&self, params: &Value) -> Answer {
        let hello = self.greeted()?;
        declare::heard(params, &hello.listens)?;
        let peer = self.peer.get().and_then(Weak::upgrade);
        let peer = peer.ok_or_else(|| Fault::from(crate::link::GONE))?;
        let mut setup = Setup::take(params, &self.machine)?;
        setup.telemetry = hello.telemetry;
        if held(&self.sessions).contains_key(&setup.id) {
            return Err(Fault::from(format!(
                "the session {} is already open; close it with session.close first or open this one under another id",
                setup.id
            )));
        }
        let link = Link::new(Arc::downgrade(&peer));
        *held(&link.session) = setup.id.clone();
        link.keep(setup.metadata.clone());
        let parts = declare::parts(params, &peer, &link)?;
        let worker = Worker {
            machine: Arc::clone(&self.machine),
            link,
            cancelled: Arc::new(AtomicBool::new(false)),
            spans: Arc::new(Mutex::new(Vec::new())),
            steering: Arc::new(Steering::default()),
        };
        let (id, opened) = worker.start(parts, setup)?;
        held(&self.sessions).insert(id.clone(), Arc::new(opened));
        Ok(calls::opened(&id))
    }

    fn found(&self, params: &Value) -> Result<Arc<Opened>, Fault> {
        let id = calls::session(params)?;
        let found = held(&self.sessions).get(&id).cloned();
        found.ok_or_else(|| {
            Fault::from(format!(
                "no session {id} is open; open it with session.open"
            ))
        })
    }

    fn close(&self, params: &Value) -> Answer {
        let opened = self.found(params)?;
        opened.cancelled.store(true, Ordering::SeqCst);
        held(&self.sessions).remove(&calls::session(params)?);
        opened.run(calls::close())
    }

    fn session(&self, method: &str, params: &Value) -> Answer {
        self.greeted()?;
        let job = match method {
            "session.open" => return self.open(params),
            "session.close" => return self.close(params),
            "session.send" => calls::send(params)?,
            "session.wake" => calls::wake(params)?,
            "session.fire" => calls::fire(params)?,
            "session.compact" => calls::compact(params)?,
            "session.waiting" => calls::waiting(),
            "session.messages" => calls::messages(),
            "session.metadata" => calls::metadata(params),
            "session.add_folder" => calls::add_folder(params)?,
            "session.spend" => calls::spend(),
            "session.run_agent" => agent_calls::run(params)?,
            "session.assign" => agent_calls::assign(params)?,
            "session.continue_agent" => agent_calls::carry_on(params)?,
            "session.threads" => agent_calls::threads(),
            "session.skill" => agent_calls::skill(params)?,
            "session.set_task" => agent_calls::set_task(params),
            "session.set_agent" => {
                let opened = self.found(params)?;
                return opened.run(agent_calls::set_agent(params, &opened.link)?);
            }
            other => return Err(Fault::from(format!("{other} is unknown; {UNKNOWN}"))),
        };
        self.found(params)?.run(job)
    }

    pub(crate) fn closed(&self) {
        let sessions: Vec<Arc<Opened>> =
            held(&self.sessions).drain().map(|(_, each)| each).collect();
        for opened in sessions {
            opened.cancelled.store(true, Ordering::SeqCst);
            let _ = opened.run(calls::close());
        }
        let loose = std::mem::take(&mut *held(&self.loose));
        let telemetry = held(&self.hello)
            .as_ref()
            .and_then(|hello| hello.telemetry.clone());
        if let Some(telemetry) = telemetry.filter(|_| !loose.is_empty()) {
            let exporter = Exporter::new(telemetry, self.machine.http.as_ref());
            loose.into_iter().for_each(|span| exporter.record(span));
            let _ = exporter.export();
        }
    }

    fn steer(&self, method: &str, params: &Value) {
        let (Ok(opened), Some(thread)) = (
            self.found(params),
            params.get("thread").and_then(Value::as_str),
        ) else {
            return;
        };
        match (method, params.get("text").and_then(Value::as_str)) {
            ("session.tell_agent", Some(text)) => opened.steering.tell(thread, text),
            ("session.stop_agent", _) => opened.steering.stop(thread),
            _ => {}
        }
    }

    fn traced(&self) -> bool {
        held(&self.hello)
            .as_ref()
            .is_some_and(|hello| hello.telemetry.is_some())
    }

    fn span(&self, params: &Value) {
        if !self.traced() {
            return;
        }
        let given = params.get("span").unwrap_or(&Value::Null);
        match params.get("session").and_then(Value::as_str) {
            Some(id) => {
                let found = held(&self.sessions).get(id).cloned();
                if let (Some(opened), Ok(span)) = (found, spans::taken(given, id)) {
                    held(&opened.spans).push(span);
                }
            }
            None => {
                if let Ok(span) = spans::taken(given, "") {
                    held(&self.loose).push(span);
                }
            }
        }
    }
}

impl Handler for Engine {
    fn handle(&self, _peer: &Peer, asked: Asked<'_>) -> Answer {
        match asked.method {
            "hello" => self.hello(asked.params),
            method if method.starts_with("session.") => self.session(method, asked.params),
            other => Err(Fault::from(format!("{other} is unknown; {UNKNOWN}"))),
        }
    }

    fn notified(&self, method: &str, params: &Value) {
        match method {
            "telemetry.span" => self.span(params),
            "session.cancel" => {
                if let Ok(opened) = self.found(params) {
                    opened.cancelled.store(true, Ordering::SeqCst);
                }
            }
            "session.stop_agent" | "session.tell_agent" => self.steer(method, params),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
