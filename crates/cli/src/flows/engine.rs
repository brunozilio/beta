use builtin::workflows::Workflow;
use json::Value;
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;
use wire::peer::{Answer, Asked, Fault, Handler, Party, Peer};

const PROTOCOL: f64 = 1.0;
const OPENING: Duration = Duration::from_secs(10);

fn program_name() -> String {
    format!("{}flow-engine", sys::brand::name())
}

pub fn variable() -> String {
    sys::brand::variable("WORKFLOW_ENGINE")
}

fn on_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    let found = env::split_paths(&path).map(|folder| folder.join(name));
    found.into_iter().find(|candidate| candidate.is_file())
}

pub fn program() -> Result<PathBuf, String> {
    if let Some(given) = env::var_os(variable()).filter(|given| !given.is_empty()) {
        let given = PathBuf::from(given);
        return match given.is_file() {
            true => Ok(given),
            false => Err(format!(
                "{} names {}, which is not a file; point it at the workflow engine",
                variable(),
                given.display()
            )),
        };
    }
    let home =
        env::var_os("HOME").map(|home| Path::new(&home).join(".local/bin").join(program_name()));
    on_path(&program_name())
        .or(home.filter(|path| path.is_file()))
        .ok_or_else(|| {
            format!(
                "the workflow engine {} is not installed; run make compile in the {}flow repository, or set {} to its path",
                program_name(),
                sys::brand::name(),
                variable()
            )
        })
}

struct Quiet;

impl Handler for Quiet {
    fn handle(&self, _peer: &Peer, asked: Asked<'_>) -> Answer {
        Err(Fault::from(format!(
            "this channel answers {} only within a run call",
            asked.method
        )))
    }
}

pub struct Engine {
    pub peer: Arc<Peer>,
    child: Child,
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn fault(fault: Fault) -> String {
    fault.message
}

fn hello() -> Value {
    Value::Object(vec![("protocol".to_string(), Value::Number(PROTOCOL))])
}

impl Engine {
    pub fn open(workflows: &[&Workflow]) -> Result<Engine, String> {
        let program = program()?;
        let mut child = Command::new(&program)
            .arg("--stdio")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|problem| format!("cannot start {}: {problem}", program.display()))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("the workflow engine gave no input or output to talk over".to_string());
        };
        let party = Party::new(
            "workflow engine",
            "the workflow engine",
            "check that the workflow engine is installed and runs",
        );
        let peer = Peer::start(party, Box::new(output), Box::new(input), Arc::new(Quiet));
        let engine = Engine { peer, child };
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
