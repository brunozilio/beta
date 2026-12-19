use crate::workflow::testing::{Gate, Probe, RUN, Rig, begin, text};
use json::Value;
use sdk::workflow::{Event, Failure, HookResult, Outcome, StepCall, Steps};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use testkit::workflow::workflow;

struct Holding {
    held: &'static str,
    ran: Mutex<Vec<String>>,
    cancelled: Mutex<Vec<(String, String)>>,
    gate: Gate,
}

impl Holding {
    fn on(held: &'static str) -> Holding {
        Holding {
            held,
            ran: Mutex::new(Vec::new()),
            cancelled: Mutex::new(Vec::new()),
            gate: Gate::new(),
        }
    }

    fn ran(&self) -> Vec<String> {
        self.ran.lock().unwrap().clone()
    }

    fn wait_for(&self, node: &str) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.ran().iter().any(|ran| ran == node) {
            assert!(Instant::now() < deadline, "{node} never started");
            thread::sleep(Duration::from_millis(2));
        }
    }
}

impl Steps for Holding {
    fn run(&self, call: &StepCall) -> Result<Value, Failure> {
        self.ran.lock().unwrap().push(call.node.clone());
        if call.node == self.held {
            self.gate.meet(1_000);
        }
        Ok(text(&format!("{}#{}", call.node, call.visit)))
    }

    fn cancel(&self, call: &StepCall, why: &Failure) {
        let cancelled = (call.node.clone(), why.kind.clone());
        self.cancelled.lock().unwrap().push(cancelled);
        self.gate.open();
    }
}

fn waits() -> sdk::workflow::Definition {
    workflow("hold")
        .step("a")
        .next("wait")
        .signal("wait", "go", None)
        .next("b")
        .step("b")
        .build()
}

#[test]
fn a_signal_sent_while_another_call_runs_a_step_is_recorded_and_carried_on_by_that_call() {
    let rig = Rig::new(vec![waits()]);
    let steps = Holding::on("a");
    let run = rig.run(&steps);
    thread::scope(|scope| {
        let first = scope.spawn(|| begin(&run, "hold", Value::Null));
        steps.wait_for("a");
        let signalled = run.signal(RUN, "go", text("now")).unwrap();
        assert_eq!(signalled, None);
        assert_eq!(run.resume(RUN).unwrap(), None);
        steps.gate.open();
        let outcome = first.join().unwrap().unwrap().outcome;
        assert_eq!(outcome, Outcome::Completed(text("b#1")));
    });
    assert_eq!(steps.ran(), ["a", "b"]);
    let received = rig
        .names(RUN)
        .iter()
        .filter(|name| **name == "SignalReceived")
        .count();
    assert_eq!(received, 1);
}

#[test]
fn a_signal_that_lands_as_the_carrier_parks_makes_it_go_round_once_more() {
    let gate = Arc::new(Gate::new());
    let held = Arc::clone(&gate);
    let parked = Probe::on("Parked", move |_| {
        held.meet(1_000);
        Ok(HookResult::default())
    });
    let rig = Rig::new(vec![waits()]).hook(parked);
    let steps = Holding::on("none");
    let run = rig.run(&steps);
    thread::scope(|scope| {
        let first = scope.spawn(|| begin(&run, "hold", Value::Null));
        let deadline = Instant::now() + Duration::from_secs(5);
        while !rig.names(RUN).contains(&"StepCompleted") || !steps.ran().contains(&"a".to_string())
        {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
        thread::sleep(Duration::from_millis(20));
        assert_eq!(run.signal(RUN, "go", Value::Null).unwrap(), None);
        gate.open();
        let outcome = first.join().unwrap().unwrap().outcome;
        assert_eq!(outcome, Outcome::Completed(text("b#1")));
    });
}

#[test]
fn a_cancel_sent_while_a_step_runs_aborts_it_ignores_its_answer_and_compensates() {
    let def = workflow("trip")
        .step("book")
        .undo("unbook")
        .next("hold")
        .step("hold")
        .next("after")
        .step("after")
        .step("unbook")
        .build();
    let rig = Rig::new(vec![def]);
    let steps = Holding::on("hold");
    let run = rig.run(&steps);
    thread::scope(|scope| {
        let first = scope.spawn(|| begin(&run, "trip", Value::Null));
        steps.wait_for("hold");
        assert_eq!(run.cancel(RUN, Some("no more".to_string())).unwrap(), None);
        let outcome = first.join().unwrap().unwrap().outcome;
        assert_eq!(outcome, Outcome::Cancelled);
    });
    assert_eq!(steps.ran(), ["book", "hold", "unbook"]);
    let cancelled = steps.cancelled.lock().unwrap().clone();
    assert_eq!(cancelled, [("hold".to_string(), "cancelled".to_string())]);
    let failed = rig
        .journal
        .events(RUN)
        .into_iter()
        .find_map(|event| match event {
            Event::StepFailed { node, failure, .. } if node == "hold" => Some(failure.kind),
            _ => None,
        });
    assert_eq!(failed.as_deref(), Some("cancelled"));
}

#[test]
fn a_start_of_a_run_another_call_carries_is_refused_with_what_to_do() {
    let rig = Rig::new(vec![waits()]);
    let steps = Holding::on("a");
    let run = rig.run(&steps);
    thread::scope(|scope| {
        let first = scope.spawn(|| begin(&run, "hold", Value::Null));
        steps.wait_for("a");
        let error = begin(&run, "hold", Value::Null).unwrap_err();
        assert!(
            error.contains("being carried on by another call"),
            "{error}"
        );
        steps.gate.open();
        first.join().unwrap().unwrap();
    });
}

#[test]
fn a_signal_to_a_run_never_started_is_refused_and_leaves_nothing_carried() {
    let rig = Rig::new(vec![waits()]);
    let steps = Holding::on("none");
    let run = rig.run(&steps);
    let error = run.signal("ghost", "go", Value::Null).unwrap_err();
    assert!(error.contains("has not started"), "{error}");
    assert!(run.resume("ghost").is_err());
    assert!(rig.carrying.claim("ghost"));
}
