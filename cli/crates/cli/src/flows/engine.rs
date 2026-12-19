use builtin::workflows::Workflow;
use json::Value;
use sdk::Platform;
use serve::{Machine, Named};
use std::io::pipe;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use wire::peer::{Answer, Asked, Fault, Handler, Party, Peer};

const PROTOCOL: f64 = 1.0;
const OPENING: Duration = Duration::from_secs(10);

fn machine() -> Machine {
    Machine {
        http: Arc::new(machine::http::Http),
        clock: Arc::new(machine::clock::Clock),
        random: Arc::new(machine::random::Random),
        platform: Platform {
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
        },
        engine: Named {
            name: sys::brand::name().to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            build: String::new(),
        },
        home: String::new(),
    }
}

struct Quiet;

impl Handler for Quiet {
    fn handle(&self, _peer: &Arc<Peer>, asked: Asked<'_>) -> Answer {
        Err(Fault::from(format!(
            "this channel answers {} only within a run call",
            asked.method
        )))
    }
}

pub struct Engine {
    pub peer: Arc<Peer>,
}

fn fault(fault: Fault) -> String {
    fault.message
}

fn hello() -> Value {
    Value::Object(vec![("protocol".to_string(), Value::Number(PROTOCOL))])
}

impl Engine {
    pub fn open(workflows: &[&Workflow]) -> Result<Engine, String> {
        let failed = |problem| format!("cannot start the workflow engine: {problem}");
        let (asked, asking) = pipe().map_err(failed)?;
        let (answered, answering) = pipe().map_err(failed)?;
        thread::Builder::new()
            .spawn(move || serve::workflow::serve(machine(), Box::new(asked), Box::new(answering)))
            .map_err(failed)?;
        let party = Party::new(
            "workflow engine",
            "the workflow engine",
            "run the command again",
        );
        let peer = Peer::start(party, Box::new(answered), Box::new(asking), Arc::new(Quiet));
        let engine = Engine { peer };
        engine
            .peer
            .ask_within("hello", hello(), OPENING)
            .map_err(fault)?;
        if !workflows.is_empty() {
            engine.register(workflows)?;
        }
        Ok(engine)
    }

    fn register(&self, workflows: &[&Workflow]) -> Result<(), String> {
        let definitions = workflows.iter().map(|each| each.definition.clone());
        let params = Value::Object(vec![(
            "definitions".to_string(),
            Value::Array(definitions.collect()),
        )]);
        let refused = |fault: Fault| {
            format!(
                "the workflow engine refused the workflows: {}",
                fault.message
            )
        };
        self.peer
            .ask_within("workflow.register", params, OPENING)
            .map(|_| ())
            .map_err(refused)
    }
}
