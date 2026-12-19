use crate::machine::Machine;
use crate::workflow::breakers::{MemoryBreakers, RemoteBreakers};
use crate::workflow::hello::{Hello, Listen};
use crate::workflow::hooks::RemoteHook;
use crate::workflow::journal::RemoteJournal;
use crate::workflow::link::Link;
use crate::workflow::params;
use crate::workflow::steps::RemoteSteps;
use harness::workflow::{Carrying, Definitions, Host, Run};
use json::Value;
use sdk::workflow::fields::{object, string};
use sdk::workflow::{Breakers, Hook, Outcome, Tracer};
use telemetry::workflow::Exporter;
use wire::workflow::codec::put;

pub(crate) const METHODS: [&str; 5] = [
    "run.start",
    "run.resume",
    "run.signal",
    "run.cancel",
    "run.query",
];

pub(crate) struct Shared<'a> {
    pub(crate) machine: &'a Machine,
    pub(crate) hello: &'a Hello,
    pub(crate) definitions: &'a Definitions,
    pub(crate) breakers: &'a MemoryBreakers,
    pub(crate) carrying: &'a Carrying,
}

struct Noted {
    link: Link,
}

impl harness::workflow::Notes for Noted {
    fn note(&self, run: &str, note: &str) {
        let params = vec![("run", string(run)), ("note", string(note))];
        self.link.tell("run.note", params);
    }

    fn carried(&self, run: &str, outcome: &Outcome) {
        let params = vec![("run", string(run)), ("outcome", outcome.to_json())];
        self.link.tell("run.carried", params);
    }
}

pub(crate) fn answer(
    shared: &Shared,
    link: &Link,
    method: &str,
    params: &Value,
) -> Result<Value, String> {
    let telemetry = shared.hello.telemetry.clone();
    let exporter = telemetry.map(|kept| Exporter::new(kept, shared.machine.http.as_ref()));
    let tracer = exporter.as_ref().map(|exporter| exporter as &dyn Tracer);
    let journal = RemoteJournal { link: link.clone() };
    let clock = shared.machine.clock.as_ref();
    let steps = RemoteSteps::new(link.clone(), clock, tracer, shared.hello.grace);
    let store = RemoteBreakers { link: link.clone() };
    let breakers: &dyn Breakers = match shared.hello.breakers {
        true => &store,
        false => shared.breakers,
    };
    let remote =
        |listen: &Listen| Box::new(RemoteHook::new(link.clone(), listen.clone())) as Box<dyn Hook>;
    let hooks: Vec<Box<dyn Hook>> = shared.hello.listens.iter().map(remote).collect();
    let notes = Noted { link: link.clone() };
    let run = Run::new(Host {
        journal: &journal,
        steps: &steps,
        breakers,
        clock: shared.machine.clock.as_ref(),
        random: shared.machine.random.as_ref(),
        notes: &notes,
        definitions: shared.definitions,
        hooks: &hooks,
        tracer,
        carrying: shared.carrying,
    });
    answered(&run, method, params)
}

fn ended(run: &str, outcome: &Outcome) -> Value {
    carried(run, Some(outcome))
}

fn carried(run: &str, outcome: Option<&Outcome>) -> Value {
    let outcome = outcome.map_or(Value::Null, Outcome::to_json);
    object(vec![("run", string(run)), ("outcome", outcome)])
}

fn answered(run: &Run, method: &str, params: &Value) -> Result<Value, String> {
    match method {
        "run.start" => {
            let started = run.start(params::start(params)?)?;
            Ok(ended(&started.run, &started.outcome))
        }
        "run.resume" => {
            let id = params::run(params, method)?;
            Ok(carried(&id, run.resume(&id)?.as_ref()))
        }
        "run.signal" => {
            let signal = params::signal(params)?;
            let outcome = run.signal(&signal.run, &signal.name, signal.payload)?;
            Ok(carried(&signal.run, outcome.as_ref()))
        }
        "run.cancel" => {
            let (id, reason) = params::cancel(params)?;
            Ok(carried(&id, run.cancel(&id, reason)?.as_ref()))
        }
        _ => {
            let id = params::run(params, method)?;
            Ok(put(&run.query(&id)?))
        }
    }
}
