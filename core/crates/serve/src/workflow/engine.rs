use crate::machine::Machine;
use crate::workflow::breakers::MemoryBreakers;
use crate::workflow::hello::{Hello, welcome};
use crate::workflow::link::Link;
use crate::workflow::register::register;
use crate::workflow::runs::{self, METHODS, Shared};
use harness::workflow::{Carrying, Definitions};
use json::Value;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use wire::peer::{Answer, Asked, Fault, Handler, Peer};

const UNKNOWN: &str = "the engine answers hello, workflow.register, run.start, run.resume, run.signal, run.cancel and run.query";

pub(crate) struct Engine {
    machine: Arc<Machine>,
    hello: OnceLock<Hello>,
    definitions: Mutex<Definitions>,
    breakers: MemoryBreakers,
    carrying: Carrying,
}

fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine {
    pub(crate) fn new(machine: Arc<Machine>) -> Engine {
        Engine {
            machine,
            hello: OnceLock::new(),
            definitions: Mutex::new(Definitions::new()),
            breakers: MemoryBreakers::default(),
            carrying: Carrying::new(),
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

    fn run(&self, peer: &Arc<Peer>, within: u64, method: &str, params: &Value) -> Answer {
        let hello = self.greeted()?;
        let definitions = held(&self.definitions).clone();
        let shared = Shared {
            machine: &self.machine,
            hello,
            definitions: &definitions,
            breakers: &self.breakers,
            carrying: &self.carrying,
        };
        let link = Link {
            peer: Arc::clone(peer),
            within,
        };
        Ok(runs::answer(&shared, &link, method, params)?)
    }
}

impl Handler for Engine {
    fn handle(&self, peer: &Arc<Peer>, asked: Asked<'_>) -> Answer {
        match asked.method {
            "hello" => self.hello(asked.params),
            "workflow.register" => self.register(asked.params),
            method if METHODS.contains(&method) => self.run(peer, asked.id, method, asked.params),
            other => Err(Fault::from(format!(
                "{} is unknown; {UNKNOWN}",
                other.escape_debug().take(64).collect::<String>()
            ))),
        }
    }

    fn in_order(&self, method: &str) -> bool {
        matches!(method, "hello" | "workflow.register")
    }
}
