use crate::breakers::MemoryBreakers;
use crate::hello::{Hello, welcome};
use crate::link::{GONE, Link};
use crate::machine::Machine;
use crate::register::register;
use crate::runs::{self, METHODS, Shared};
use harness::Definitions;
use json::Value;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use wire::peer::{Answer, Asked, Fault, Handler, Peer};

const UNKNOWN: &str = "the engine answers hello, workflow.register, run.start, run.resume, run.signal, run.cancel and run.query";

pub(crate) struct Engine {
    machine: Arc<Machine>,
    pub(crate) peer: OnceLock<Weak<Peer>>,
    hello: OnceLock<Hello>,
    definitions: Mutex<Definitions>,
    breakers: MemoryBreakers,
}

fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine {
    pub(crate) fn new(machine: Arc<Machine>) -> Engine {
        Engine {
            machine,
            peer: OnceLock::new(),
            hello: OnceLock::new(),
            definitions: Mutex::new(Definitions::new()),
            breakers: MemoryBreakers::default(),
        }
    }

    fn greeted(&self) -> Result<&Hello, Fault> {
        self.hello.get().ok_or_else(|| {
            Fault::from("say hello first, with the protocol and the events the channel listens to")
        })
    }

    fn hello(&self, params: &Value) -> Answer {
        let hello = Hello::take(params)?;
        self.hello.set(hello).map_err(|_| {
            Fault::from(
                "hello was already said on this connection; start the engine again to say another",
            )
        })?;
        Ok(welcome(&self.machine))
    }

    fn register(&self, params: &Value) -> Answer {
        self.greeted()?;
        Ok(register(&mut held(&self.definitions), params)?)
    }

    fn run(&self, within: u64, method: &str, params: &Value) -> Answer {
        let hello = self.greeted()?;
        let peer = self.peer.get().and_then(Weak::upgrade);
        let peer = peer.ok_or_else(|| Fault::from(GONE))?;
        let definitions = held(&self.definitions).clone();
        let shared = Shared {
            machine: &self.machine,
            hello,
            definitions: &definitions,
            breakers: &self.breakers,
        };
        let link = Link { peer, within };
        Ok(runs::answer(&shared, &link, method, params)?)
    }
}

impl Handler for Engine {
    fn handle(&self, _peer: &Peer, asked: Asked<'_>) -> Answer {
        match asked.method {
            "hello" => self.hello(asked.params),
            "workflow.register" => self.register(asked.params),
            method if METHODS.contains(&method) => self.run(asked.id, method, asked.params),
            other => Err(Fault::from(format!(
                "{} is unknown; {UNKNOWN}",
                other.escape_debug().take(64).collect::<String>()
            ))),
        }
    }
}
