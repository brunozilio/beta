use super::{Closed, End, Hub, Said};
use crate::spec::Spec;
use crate::spec::tests::spec;
use crate::value::{number, object, string, text};
use json::Value;
use local::sandbox::Posture;
use std::time::Duration;

const SOON: Duration = Duration::from_millis(50);

fn said(id: &str, boot: &str, heard: f64) -> Value {
    let mut asked = vec![("id", string(id)), ("boot", string(boot))];
    asked.push(("name", string("Mac")));
    asked.push(("cores", Value::Number(8.0)));
    asked.push(("heard", Value::Number(heard)));
    object(asked)
}

fn orders(hub: &Hub, asked: &Value) -> Vec<Value> {
    let (status, told) = hub.answer("next", ("l", asked), &[]);
    assert_eq!(status, 200);
    told.get("orders").unwrap().as_array().unwrap().to_vec()
}

fn joined(hub: &Hub) {
    hub.arrived("l", &said("w", "b1", 0.0));
}

fn about(run: &str, more: (&str, f64)) -> Value {
    object(vec![("run", string(run)), (more.0, Value::Number(more.1))])
}

fn order(each: &Value) -> &Value {
    each.get("order").unwrap()
}

#[test]
fn a_command_goes_to_its_worker_and_its_output_and_status_come_back() {
    let hub = Hub::default();
    assert!(hub.open("w", &spec()).is_err());
    joined(&hub);
    let handle = hub.open("w", &spec()).unwrap();
    let asked = orders(&hub, &said("w", "b1", 0.0));
    let run = text(order(&asked[0]), "run");
    assert_eq!(
        Spec::read(order(&asked[0]).get("spec").unwrap()),
        Ok(spec())
    );
    handle.write(b"typed");
    handle.close();
    let (_, fed) = hub.answer("in", ("l", &about(&run, ("from", 0.0))), &[]);
    assert_eq!(text(&fed, "data"), encoding::base64::encode(b"typed"));
    hub.answer("out", ("l", &about(&run, ("from", 0.0))), b"one");
    assert_eq!(handle.next(SOON), Some(Said::Output(b"one".to_vec())));
    hub.answer("over", ("l", &about(&run, ("status", 3.0))), &[]);
    assert_eq!(handle.next(SOON), Some(Said::End(End::Status(3))));
}

#[test]
fn a_worker_says_which_image_it_lacks_with_the_command_that_failed_and_when_it_has_it() {
    let hub = Hub::default();
    joined(&hub);
    let _handle = hub.open("w", &spec()).unwrap();
    let asked = orders(&hub, &said("w", "b1", 0.0));
    let over = object(vec![
        ("run", string(&text(order(&asked[0]), "run"))),
        ("status", Value::Number(125.0)),
        ("lacks", string("localhost/tools:1")),
    ]);
    hub.answer("over", ("l", &over), &[]);
    assert_eq!(hub.online()[0].lacks, "localhost/tools:1");
    joined(&hub);
    assert_eq!(hub.online()[0].lacks, "");
}

#[test]
fn what_is_sent_twice_over_a_bad_line_counts_once() {
    let hub = Hub::default();
    joined(&hub);
    let handle = hub.open("w", &spec()).unwrap();
    let first = orders(&hub, &said("w", "b1", 0.0));
    let again = orders(&hub, &said("w", "b1", 0.0));
    assert_eq!(first, again);
    let run = text(order(&first[0]), "run");
    hub.answer("out", ("l", &about(&run, ("from", 0.0))), b"one");
    hub.answer("out", ("l", &about(&run, ("from", 0.0))), b"onetwo");
    assert_eq!(handle.next(SOON), Some(Said::Output(b"onetwo".to_vec())));
    drop(handle);
    let heard = number(&first[0], "at") as f64;
    let left = orders(&hub, &said("w", "b1", heard));
    assert_eq!(left.len(), 1);
    assert_eq!(text(order(&left[0]), "do"), "kill");
}

#[test]
fn a_worker_that_starts_again_or_is_disconnected_loses_what_it_ran() {
    let hub = Hub::default();
    joined(&hub);
    let one = hub.open("w", &spec()).unwrap();
    hub.arrived("l", &said("w", "b2", 0.0));
    assert_eq!(one.next(SOON), Some(Said::End(End::Lost)));
    let two = hub.open("w", &spec()).unwrap();
    hub.dismiss("w");
    assert_eq!(two.next(SOON), Some(Said::End(End::Lost)));
    assert!(hub.online().is_empty());
    let (status, _) = hub.answer("next", ("l", &said("w", "b2", 0.0)), &[]);
    assert_eq!(status, 410);
    hub.arrived("l", &said("w", "b3", 0.0));
    assert_eq!(hub.online().len(), 1);
}

#[test]
fn a_worker_reaches_only_its_own_commands() {
    let hub = Hub::default();
    joined(&hub);
    let handle = hub.open("w", &spec()).unwrap();
    let told = hub.answer("out", ("other", &about(&handle.id, ("from", 0.0))), b"x");
    assert_eq!(told.0, 410);
    assert_eq!(
        hub.answer("over", ("other", &about(&handle.id, ("status", 0.0))), &[])
            .0,
        410
    );
    assert_eq!(handle.next(SOON), None);
}

#[test]
fn a_draft_never_reaches_a_worker_that_does_not_know_it() {
    let hub = Hub::default();
    joined(&hub);
    let draft = Spec {
        posture: Posture::Draft,
        ..spec()
    };
    let Err(Closed::Old(why)) = hub.open("w", &draft) else {
        panic!("an older worker took a draft");
    };
    assert!(why.contains("Mac") && why.contains("update"), "{why}");
    assert!(orders(&hub, &said("w", "b1", 0.0)).is_empty());
    let Value::Object(mut newer) = said("w", "b1", 0.0) else {
        return;
    };
    let knows = Value::Array(vec![string("draft")]);
    newer.push(("knows".to_string(), knows));
    hub.arrived("l", &Value::Object(newer));
    assert!(hub.open("w", &draft).is_ok());
}

#[test]
fn a_worker_whose_request_waits_as_long_as_it_may_is_not_lost() {
    let hub = Hub::default();
    joined(&hub);
    let handle = hub.open("w", &spec()).unwrap();
    let quiet = |seconds: u64| {
        let at = std::time::Instant::now().checked_sub(Duration::from_secs(seconds));
        hub.held().links.get_mut("w").unwrap().at = at.unwrap();
    };
    quiet(crate::program::line::PATIENCE);
    assert_eq!(handle.next(SOON), None);
    quiet(90);
    assert_eq!(handle.next(SOON), Some(Said::End(End::Lost)));
}

#[test]
fn a_worker_that_outlived_the_server_gets_the_first_command_given_between_two_of_its_requests() {
    let hub = Hub::default();
    hub.arrived("l", &said("w", "b1", 57.0));
    let _handle = hub.open("w", &spec()).unwrap();
    let asked = orders(&hub, &said("w", "b1", 57.0));
    assert_eq!(asked.len(), 1);
    assert_eq!(text(order(&asked[0]), "do"), "run");
    let heard = number(&asked[0], "at") as f64;
    let _next = hub.open("w", &spec()).unwrap();
    assert_eq!(orders(&hub, &said("w", "b1", heard)).len(), 1);
}

#[test]
fn a_worker_that_says_it_heard_a_command_never_sent_loses_none() {
    let hub = Hub::default();
    assert!(hub.arrived("l", &said("w", "b1", 0.0)));
    let _handle = hub.open("w", &spec()).unwrap();
    assert_eq!(orders(&hub, &said("w", "b1", 1.0)).len(), 1);
    assert!(hub.arrived("l", &said("w", "b1", 1.0)));
    assert!(hub.held().links.get("w").unwrap().orders.is_empty());
}

#[test]
fn a_worker_that_heard_more_than_can_be_counted_is_still_taken() {
    let hub = Hub::default();
    assert!(hub.arrived("l", &said("w", "b1", 1e19)));
    let _handle = hub.open("w", &spec()).unwrap();
    assert_eq!(orders(&hub, &said("w", "b1", 1e19)).len(), 1);
}

#[test]
fn a_command_never_takes_the_number_one_had_before_the_server_started_again() {
    let run = || {
        let hub = Hub::default();
        joined(&hub);
        hub.open("w", &spec()).unwrap().id.clone()
    };
    assert_ne!(run(), run());
}
