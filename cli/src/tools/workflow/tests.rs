use super::*;
use crate::workflows::{Ledger, Record};
use json::Value;
use testkit::Rig;

fn desk() -> Arc<Desk> {
    Arc::new(Desk {
        runner: Runner {
            granted: Default::default(),
            program: "/bin/demo".to_string(),
            home: "/home".to_string(),
            environment: Vec::new(),
        },
        personal: "/me".to_string(),
    })
}

fn started(rig: &Rig) -> String {
    let started = rig.shell.started.lock().unwrap();
    started
        .last()
        .map(|(line, _)| line.clone())
        .unwrap_or_default()
}

fn named(name: &str) -> Box<dyn Tool> {
    let all = tools(&desk());
    all.into_iter().find(|tool| tool.name() == name).unwrap()
}

#[test]
fn a_run_starts_in_the_background_under_a_fresh_id() {
    let rig = Rig::new();
    let input = json::parse(r#"{"workflow":"release","input":{"args":"1.2"}}"#).unwrap();
    let said = named("WorkflowRun").run(&rig.ctx(), &input).unwrap();
    assert!(said.contains("Started the run release-"));
    let line = started(&rig);
    assert!(line.contains("workflow 'run' 'release' '--run' 'release-"));
    assert!(line.ends_with("'--input' '{\"args\":\"1.2\"}'"));
}

#[test]
fn a_signal_or_a_cancel_needs_a_good_run_id() {
    let rig = Rig::new();
    let bad = json::parse(r#"{"run":"../x","name":"go"}"#).unwrap();
    assert!(named("WorkflowSignal").run(&rig.ctx(), &bad).is_err());
    let good = json::parse(r#"{"run":"r-1","reason":"late"}"#).unwrap();
    named("WorkflowCancel").run(&rig.ctx(), &good).unwrap();
    assert!(started(&rig).ends_with("'cancel' 'r-1' '--reason' 'late'"));
}

#[test]
fn the_status_lists_the_runs_or_tells_one() {
    let rig = Rig::new();
    let ledger = Ledger {
        files: &rig.files,
        home: "/home",
    };
    let record = Record {
        run: "r-1".to_string(),
        status: "parked".to_string(),
        signals: vec!["approved".to_string()],
        ..Record::default()
    };
    ledger.keep(&record).unwrap();
    ledger.note("r-1", "step test done").unwrap();
    let status = named("WorkflowStatus");
    let listed = status.run(&rig.ctx(), &Value::Object(Vec::new())).unwrap();
    assert!(listed.contains("- r-1 waits for the signal approved"));
    let one = json::parse(r#"{"run":"r-1"}"#).unwrap();
    let told = status.run(&rig.ctx(), &one).unwrap();
    assert!(told.ends_with("step test done"));
}

#[test]
fn only_the_tools_that_start_work_ask_for_approval() {
    let writers: Vec<&str> = tools(&desk())
        .iter()
        .filter(|tool| !tool.read_only())
        .map(|tool| tool.name())
        .collect();
    assert_eq!(
        writers,
        vec!["WorkflowRun", "WorkflowSignal", "WorkflowCancel"]
    );
}
