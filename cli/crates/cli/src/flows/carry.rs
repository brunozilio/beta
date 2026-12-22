use super::approved;
use super::claim::{Carrying, carrying};
use super::engine::Engine;
use super::loaded::{Loaded, loaded};
use super::serve::{Channel, said};
use super::steps::Place;
use builtin::workflows::{Ledger, RUNNING, Record, Workflow, checked, fresh_run};
use json::Value;
use sdk::ports::{Clock, Random};
use std::env;
use wire::peer::Fault;

pub struct Asking<'a> {
    pub method: &'a str,
    pub params: Value,
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    let fields = fields
        .into_iter()
        .map(|(key, value)| (key.to_string(), value));
    Value::Object(fields.collect())
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn program() -> Result<String, String> {
    let path = env::current_exe()
        .map_err(|problem| format!("cannot find this program to run a step: {problem}"))?;
    Ok(path.to_string_lossy().into_owned())
}

fn opened<'a>(
    loaded: &'a Loaded,
    workflow: &'a Workflow,
) -> Result<(Engine, Vec<&'a Workflow>), String> {
    let mut all = vec![workflow];
    all.extend(loaded.others(&workflow.name));
    match Engine::open(&all) {
        Ok(engine) => Ok((engine, all)),
        Err(_) => Engine::open(&[workflow]).map(|engine| (engine, vec![workflow])),
    }
}

pub fn check(home: &str, name: &str, folder: Option<&str>) -> Result<String, String> {
    let loaded = loaded(home, folder)?;
    let workflow = loaded.named(name)?;
    Engine::open(&[workflow])?;
    Ok(format!(
        "{name} version {} is ready to run: {}",
        workflow.version, workflow.folder
    ))
}

fn settled(
    record: &mut Record,
    answered: Result<Value, Fault>,
    now_ms: i64,
) -> Result<String, String> {
    record.updated_ms = now_ms;
    let answer = answered.map_err(|fault| {
        record.status = "failed".to_string();
        record.failure = format!(
            "{}; carry it on with {} workflow resume {}",
            fault.message,
            sys::brand::name(),
            record.run
        );
        record.failure.clone()
    })?;
    let outcome = answer.get("outcome").unwrap_or(&Value::Null);
    let status = outcome.get("status").and_then(Value::as_str);
    let Some(status) = status else {
        return Ok(format!("another call is carrying {} on", record.run));
    };
    record.status = status.to_string();
    record.wake_ms = outcome.get("wake").and_then(Value::as_f64).unwrap_or(0.0) as i64;
    let signals = outcome
        .get("signals")
        .and_then(Value::as_array)
        .unwrap_or_default();
    record.signals = signals
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    record.output = outcome
        .get("output")
        .map(Value::to_json)
        .unwrap_or_default();
    let failure = outcome
        .get("failure")
        .and_then(|failure| failure.get("message"));
    record.failure = failure.and_then(Value::as_str).unwrap_or("").to_string();
    Ok(record.said())
}

fn confined(home: &str, folder: &str) -> Result<Option<local::sandbox::Sandbox>, String> {
    let (store, _) = crate::app::machine::stores(home);
    let user = builtin::store::Store::config(&store)?.unwrap_or(Value::Null);
    let inherited = crate::app::launcher::inherited();
    let sandbox = crate::app::sandbox::of(&user, (folder, home), &inherited)?;
    Ok(sandbox.map(|sandbox| {
        let (sandbox, told) = sandbox.settled();
        if let Some(told) = told {
            remote::journal::note(std::path::Path::new(home), &told);
        }
        sandbox
    }))
}

fn carried(
    home: &str,
    record: &mut Record,
    (asking, carrying): (Asking, &Carrying),
) -> Result<String, String> {
    let loaded = loaded(home, Some(&record.folder))?;
    let workflow = loaded.named(&record.workflow)?;
    let (engine, workflows) = opened(&loaded, workflow)?;
    if let Err(problem) = approved::held(record, &workflows, &approved::asked) {
        return Err(approved::stopped(home, record, problem));
    }
    let files = local::files::Files;
    let program = program()?;
    let channel = Channel {
        ledger: Ledger {
            files: &files,
            home,
        },
        workflows: &workflows,
        place: Place {
            program: &program,
            folder: &loaded.folder,
            trusted: loaded.trusted,
            sandbox: confined(home, &loaded.folder)?,
        },
    };
    let serve = |method: &str, params: &Value| channel.serve(method, params);
    let answered = engine.peer.call(asking.method, asking.params, None, &serve);
    let now = local::clock::Clock.now_ms();
    let outcome = settled(record, answered, now);
    if !carrying.kept() {
        return Err(format!(
            "{} was taken over by another process; it carries the run on now",
            record.run
        ));
    }
    let _ = channel.ledger.keep(record);
    if record.wake_ms > 0 {
        let _ = remote::process::revive(std::path::Path::new(home));
    }
    let line = outcome.clone().unwrap_or_else(|problem| problem);
    said(&channel.ledger, &record.run, &line);
    match record.status.as_str() {
        "failed" => Err(line),
        _ => outcome,
    }
}

pub struct Start<'a> {
    pub name: &'a str,
    pub input: &'a Value,
    pub run: Option<&'a str>,
    pub folder: Option<&'a str>,
}

pub fn start(home: &str, start: &Start) -> Result<String, String> {
    let loaded = loaded(home, start.folder)?;
    let workflow = loaded.named(start.name)?;
    let now = local::clock::Clock.now_ms();
    let run = match start.run {
        Some(given) => given.to_string(),
        None => fresh_run(start.name, now, &local::random::Random.token(6)),
    };
    checked(&run)?;
    let carrying = carrying(home, &run)?;
    let files = local::files::Files;
    let ledger = Ledger {
        files: &files,
        home,
    };
    if ledger.record(&run).is_ok() {
        return Err(format!(
            "a run named {run} exists already; carry it on with `workflow resume {run}` or pick another --run"
        ));
    }
    let mut record = Record {
        run: run.clone(),
        workflow: workflow.name.clone(),
        folder: loaded.folder.clone(),
        status: RUNNING.to_string(),
        started_ms: now,
        updated_ms: now,
        ..Record::default()
    };
    ledger.keep(&record)?;
    let params = object(vec![
        ("workflow", text(&workflow.name)),
        ("version", Value::Number(workflow.version as f64)),
        ("run", text(&run)),
        ("input", start.input.clone()),
    ]);
    let asking = Asking {
        method: "run.start",
        params,
    };
    carried(home, &mut record, (asking, &carrying))
}

pub fn again(home: &str, run: &str, asking: Asking) -> Result<String, String> {
    checked(run)?;
    let carrying = carrying(home, run)?;
    let files = local::files::Files;
    let mut record = Ledger {
        files: &files,
        home,
    }
    .record(run)?;
    record.status = RUNNING.to_string();
    record.wake_ms = 0;
    Ledger {
        files: &files,
        home,
    }
    .keep(&record)?;
    carried(home, &mut record, (asking, &carrying))
}

pub fn asking<'a>(method: &'a str, run: &str, more: Vec<(&str, Value)>) -> Asking<'a> {
    let mut fields = vec![("run", text(run))];
    fields.extend(more);
    Asking {
        method,
        params: object(fields),
    }
}
