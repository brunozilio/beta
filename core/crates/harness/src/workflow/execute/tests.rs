use crate::workflow::execute::execute;
use crate::workflow::testing::{Gate, text};
use json::Value;
use sdk::workflow::{Failure, StepCall, Steps};
use std::sync::Mutex;
use testkit::workflow::TestClock;

fn call(node: &str, timeout: Option<u64>) -> StepCall {
    StepCall {
        run: "r1".to_string(),
        workflow: "w".to_string(),
        version: 1,
        node: node.to_string(),
        visit: 1,
        attempt: 1,
        key: node.to_string(),
        input: Value::Null,
        state: Value::Null,
        timeout,
        trace: String::new(),
        span: String::new(),
    }
}

struct Mixed<'a> {
    clock: &'a TestClock,
    gate: Gate,
    cancelled: Mutex<Vec<String>>,
}

impl Steps for Mixed<'_> {
    fn run(&self, call: &StepCall) -> Result<Value, Failure> {
        match call.node.as_str() {
            "panics" => panic!("the step broke"),
            "hangs" => {
                self.clock.advance(10_000);
                self.gate.meet(1_000);
                Ok(text("too late"))
            }
            node => Ok(text(node)),
        }
    }

    fn cancel(&self, call: &StepCall, _why: &Failure) {
        self.cancelled.lock().unwrap().push(call.node.clone());
        self.gate.open();
    }
}

#[test]
fn answers_come_back_in_call_order_with_timeouts_and_panics_as_failures() {
    let clock = TestClock::default();
    let steps = Mixed {
        clock: &clock,
        gate: Gate::new(),
        cancelled: Mutex::default(),
    };
    let calls = [
        call("quick", None),
        call("hangs", Some(1_000)),
        call("panics", None),
    ];
    let answers = execute(&steps, &clock, &calls, &|_| false);
    assert_eq!(answers[0].result, Ok(text("quick")));
    let timed_out = answers[1].result.clone().unwrap_err();
    assert_eq!(timed_out.kind, "timeout");
    assert!(timed_out.message.contains("1000 ms"));
    assert!(
        answers[2]
            .result
            .clone()
            .unwrap_err()
            .message
            .contains("panics")
    );
    assert_eq!(*steps.cancelled.lock().unwrap(), ["hangs"]);
}

#[test]
fn a_single_step_without_a_timeout_runs_on_the_calling_thread() {
    let clock = TestClock::default();
    let steps = Mixed {
        clock: &clock,
        gate: Gate::new(),
        cancelled: Mutex::default(),
    };
    let answers = execute(&steps, &clock, &[call("alone", None)], &|_| false);
    assert_eq!(answers[0].result, Ok(text("alone")));
    assert!(execute(&steps, &clock, &[], &|_| false).is_empty());
}
