use super::{Channel, Said, echo, open, parsed, status_of};
use json::Value;
use sdk::workflow::fields::object;
use sdk::workflow::{Event, StepCall};
use testkit::workflow::workflow;
use wire::workflow::codec::{Wire, put};

const HAMMERED: usize = 300;

#[test]
fn a_run_call_sent_in_the_first_instant_of_a_connection_always_reaches_the_channel() {
    for round in 0..HAMMERED {
        let channel = open();
        let definitions = vec![workflow("line").chain(&["a", "b"]).build()];
        channel.request("hello", parsed(r#"{"protocol":1}"#));
        channel.request(
            "workflow.register",
            object(vec![("definitions", put(&definitions))]),
        );
        let params = format!(r#"{{"workflow":"line","run":"l-{round}"}}"#);
        let id = channel.request("run.start", parsed(&params));
        let serve = |method: &str, params: &Value| channel.steps(method, params, &echo);
        let said = channel.until(id, &serve);
        assert_eq!(status_of(&said), "completed", "round {round}: {said:?}");
    }
}

enum Heard {
    Answer(u64, Said),
    Step(Value, Box<StepCall>),
    Cancel(Value),
}

fn hear(channel: &Channel) -> Heard {
    loop {
        let message = channel.read();
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let method = message.get("method").and_then(Value::as_str);
        match (method, message.get("id")) {
            (None, Some(id)) => {
                let id = id.as_f64().unwrap() as u64;
                return Heard::Answer(id, Channel::answer_of(&message));
            }
            (Some("step.cancel"), None) => return Heard::Cancel(params),
            (Some("step.run"), Some(id)) => {
                return Heard::Step(id.clone(), Box::new(StepCall::take(&params).unwrap()));
            }
            (Some(method), Some(id)) => channel.reply(id, channel.steps(method, &params, &echo)),
            _ => {}
        }
    }
}

fn outcome_of(said: &Said) -> Value {
    said.as_ref().unwrap().get("outcome").cloned().unwrap()
}

#[test]
fn a_signal_sent_while_a_step_is_in_flight_is_answered_at_once_and_taken_by_the_call_in_flight() {
    let channel = open();
    let waits = workflow("hold")
        .step("a")
        .next("wait")
        .signal("wait", "go", None)
        .next("b")
        .step("b")
        .build();
    channel.ready("", vec![waits]);
    let start = channel.request("run.start", parsed(r#"{"workflow":"hold","run":"h-1"}"#));
    let mut ran = Vec::new();
    let mut held = None;
    let mut signal = 0;
    let said = loop {
        match hear(&channel) {
            Heard::Step(id, call) if call.node == "a" => {
                ran.push(call.node.clone());
                held = Some((id, call));
                let params = r#"{"run":"h-1","name":"go","payload":{"by":"the step"}}"#;
                signal = channel.request("run.signal", parsed(params));
            }
            Heard::Step(id, call) => {
                ran.push(call.node.clone());
                channel.reply(&id, Ok(echo(&call).put()));
            }
            Heard::Answer(id, said) if id == signal => {
                assert_eq!(outcome_of(&said), Value::Null, "{said:?}");
                let (id, call) = held.take().unwrap();
                channel.reply(&id, Ok(echo(&call).put()));
            }
            Heard::Answer(id, said) if id == start => break said,
            Heard::Answer(id, said) => panic!("unexpected answer {id}: {said:?}"),
            Heard::Cancel(params) => panic!("unexpected step.cancel {params:?}"),
        }
    };
    assert_eq!(status_of(&said), "completed", "{said:?}");
    assert_eq!(ran, ["a", "b"]);
    let events = channel.journal.events("h-1");
    let received = events
        .iter()
        .filter(|event| matches!(event, Event::SignalReceived { .. }));
    assert_eq!(received.count(), 1);
}

#[test]
fn a_cancel_sent_while_a_step_is_in_flight_aborts_it_ignores_its_answer_and_compensates() {
    let channel = open();
    let trip = workflow("trip")
        .step("book")
        .undo("unbook")
        .next("hold")
        .step("hold")
        .next("after")
        .step("after")
        .step("unbook")
        .build();
    channel.ready("", vec![trip]);
    let start = channel.request("run.start", parsed(r#"{"workflow":"trip","run":"t-1"}"#));
    let mut ran = Vec::new();
    let mut held = None;
    let mut cancel = 0;
    let mut cancels = Vec::new();
    let said = loop {
        match hear(&channel) {
            Heard::Step(id, call) if call.node == "hold" => {
                ran.push(call.node.clone());
                held = Some((id, call));
                cancel =
                    channel.request("run.cancel", parsed(r#"{"run":"t-1","reason":"no more"}"#));
            }
            Heard::Step(id, call) => {
                ran.push(call.node.clone());
                channel.reply(&id, Ok(echo(&call).put()));
            }
            Heard::Cancel(params) => {
                cancels.push(params);
                let (id, call) = held.take().unwrap();
                channel.reply(&id, Ok(echo(&call).put()));
            }
            Heard::Answer(id, said) if id == cancel => {
                assert_eq!(outcome_of(&said), Value::Null, "{said:?}");
            }
            Heard::Answer(id, said) if id == start => break said,
            Heard::Answer(id, said) => panic!("unexpected answer {id}: {said:?}"),
        }
    };
    assert_eq!(status_of(&said), "cancelled", "{said:?}");
    assert_eq!(ran, ["book", "hold", "unbook"]);
    assert_eq!(cancels.len(), 1);
    let kind = cancels[0]
        .get("failure")
        .and_then(|failure| failure.get("kind"));
    assert_eq!(kind.and_then(Value::as_str), Some("cancelled"));
    let events = channel.journal.events("t-1");
    let completed = events
        .iter()
        .any(|event| matches!(event, Event::StepCompleted { node, .. } if node == "hold"));
    assert!(!completed);
    assert!(matches!(events.last(), Some(Event::WorkflowCancelled)));
}
