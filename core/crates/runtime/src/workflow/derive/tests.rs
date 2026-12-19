use crate::workflow::testing::{Driver, START, echo};
use json::Value;
use sdk::workflow::{Event, Outcome};
use testkit::workflow::workflow;

#[test]
fn a_parked_run_wakes_at_its_earliest_timer() {
    let def = workflow("fan")
        .parallel("fan", &["x", "y"], sdk::workflow::Join::All)
        .sleep("x", 500)
        .sleep("y", 200)
        .build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    assert_eq!(
        driver.turn(),
        Some(Outcome::Parked {
            wake: Some(START + 200),
            signals: vec![]
        })
    );
}

#[test]
fn a_timer_is_fired_only_once_it_is_due() {
    let def = workflow("nap").sleep("nap", 100).build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    driver.turn();
    driver.now = START + 99;
    assert_eq!(driver.decide().record, vec![]);
    driver.now = START + 100;
    let fired = driver.decide().record;
    assert_eq!(
        fired.first(),
        Some(&Event::TimerFired {
            timer: "sleep:1:nap".to_string()
        })
    );
}

#[test]
fn a_signal_that_arrived_after_its_timeout_was_due_loses_to_the_timeout() {
    let def = workflow("ok").signal("wait", "go", Some(100)).build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    driver.turn();
    driver.now = START + 150;
    driver.push(Event::SignalReceived {
        name: "go".to_string(),
        payload: Value::Bool(true),
    });
    let record = driver.decide().record;
    assert_eq!(
        record.first(),
        Some(&Event::TimerFired {
            timer: "timeout:1:wait".to_string()
        })
    );
}
