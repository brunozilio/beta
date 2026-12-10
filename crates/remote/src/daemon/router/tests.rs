use super::*;
use std::sync::mpsc::{Receiver, channel};

fn drain(inbox: &Receiver<String>) -> Vec<Value> {
    inbox
        .try_iter()
        .filter_map(|line| json::parse(&line).ok())
        .collect()
}

fn kinds(messages: &[Value]) -> Vec<String> {
    messages
        .iter()
        .map(|message| kind(message).to_string())
        .collect()
}

fn register(router: &Router, id: &str, origin: &str, ticket: &str) -> Receiver<String> {
    let (outbox, inbox) = channel();
    let hello = json::parse(&format!(
        r#"{{"id":"{id}","origin":"{origin}","ticket":"{ticket}","workspace":"/w","title":"T","model":"m"}}"#
    ))
    .unwrap();
    router.agent_register(&hello, outbox).unwrap();
    inbox
}

fn scratch() -> Router {
    let home = std::env::temp_dir().join(format!("remote-router-{}", std::process::id()));
    Router::new(&home, "Test Mac")
}

#[test]
fn a_phone_sees_the_list_and_opening_a_session_joins_it() {
    let router = scratch();
    let agent = register(&router, "s1", "terminal", "");
    let (outbox, phone_inbox) = channel();
    let phone = router.phone_link(outbox);
    assert!(files::paired(&router.state().home));
    let listed = drain(&phone_inbox);
    assert_eq!(kinds(&listed), ["sessions"]);
    assert_eq!(
        text(
            &listed[0].get("sessions").unwrap().as_array().unwrap()[0],
            "id"
        ),
        "s1"
    );
    router.phone_said(
        phone,
        &json::parse(r#"{"type":"open","session":"s1","columns":56,"rows":40}"#).unwrap(),
    );
    let joined = drain(&agent);
    assert_eq!(kinds(&joined), ["join"]);
    assert_eq!(whole(&joined[0], "phone"), Some(phone));
    assert_eq!(whole(&joined[0], "columns"), Some(56));
    assert_eq!(whole(&joined[0], "rows"), Some(40));
}

#[test]
fn keys_and_sizes_reach_only_the_session_the_phone_has_open() {
    let router = scratch();
    let agent = register(&router, "s1", "terminal", "");
    let (outbox, phone_inbox) = channel();
    let phone = router.phone_link(outbox);
    let keys = json::parse(r#"{"type":"keys","data":"hi\r"}"#).unwrap();
    router.phone_said(phone, &keys);
    assert_eq!(kinds(&drain(&phone_inbox)), ["sessions", "error"]);
    router.phone_said(
        phone,
        &json::parse(r#"{"type":"open","session":"s1"}"#).unwrap(),
    );
    router.phone_said(phone, &keys);
    router.phone_said(
        phone,
        &json::parse(r#"{"type":"size","columns":50,"rows":30}"#).unwrap(),
    );
    let got = drain(&agent);
    assert_eq!(kinds(&got), ["join", "in", "in"]);
    assert_eq!(text(got[1].get("body").unwrap(), "data"), "hi\r");
    assert_eq!(kind(got[2].get("body").unwrap()), "size");
    router.phone_said(phone, &json::parse(r#"{"type":"close"}"#).unwrap());
    router.phone_said(phone, &keys);
    assert_eq!(kinds(&drain(&agent)), ["leave"]);
    assert_eq!(kinds(&drain(&phone_inbox)), ["error"]);
}

#[test]
fn session_output_reaches_only_the_phones_watching_it_and_names_the_session() {
    let router = scratch();
    let _agent = register(&router, "s1", "terminal", "");
    let (watching, watching_inbox) = channel();
    let (idle, idle_inbox) = channel();
    let first = router.phone_link(watching);
    router.phone_link(idle);
    router.phone_said(
        first,
        &json::parse(r#"{"type":"open","session":"s1"}"#).unwrap(),
    );
    drain(&watching_inbox);
    drain(&idle_inbox);
    router.agent_said(
        "s1",
        &json::parse(r#"{"type":"out","to":null,"body":{"type":"screen","data":"x"}}"#).unwrap(),
    );
    let got = drain(&watching_inbox);
    assert_eq!(kinds(&got), ["screen"]);
    assert_eq!(text(&got[0], "session"), "s1");
    assert!(drain(&idle_inbox).is_empty());
}

#[test]
fn a_started_session_is_announced_and_opened_for_the_phone_that_asked() {
    let router = scratch();
    let (outbox, phone_inbox) = channel();
    let phone = router.phone_link(outbox);
    let folder = std::env::temp_dir();
    let asked = format!(r#"{{"type":"start","workspace":"{}"}}"#, folder.display());
    let start = router
        .phone_said(phone, &json::parse(&asked).unwrap())
        .unwrap();
    drain(&phone_inbox);
    let agent = register(&router, "s2", "phone", &start.ticket);
    assert_eq!(kinds(&drain(&phone_inbox)), ["started", "sessions"]);
    assert!(drain(&agent).is_empty());
}

#[test]
fn a_relative_or_missing_folder_is_refused() {
    let router = scratch();
    let (outbox, phone_inbox) = channel();
    let phone = router.phone_link(outbox);
    drain(&phone_inbox);
    for folder in ["relative/path", "/no/such/folder/anywhere"] {
        let asked = format!(r#"{{"type":"start","workspace":"{folder}"}}"#);
        assert!(
            router
                .phone_said(phone, &json::parse(&asked).unwrap())
                .is_none()
        );
    }
    assert_eq!(kinds(&drain(&phone_inbox)), ["error", "error"]);
}

#[test]
fn only_sessions_started_from_a_phone_can_be_ended_from_one() {
    let router = scratch();
    let terminal = register(&router, "t", "terminal", "");
    let started = register(&router, "p", "phone", "");
    let (outbox, _inbox) = channel();
    let phone = router.phone_link(outbox);
    for session in ["t", "p"] {
        let asked = format!(r#"{{"type":"end","session":"{session}"}}"#);
        router.phone_said(phone, &json::parse(&asked).unwrap());
    }
    assert!(drain(&terminal).is_empty());
    assert_eq!(kinds(&drain(&started)), ["end"]);
}

#[test]
fn a_session_that_leaves_closes_on_the_phones_watching_it() {
    let router = scratch();
    let _agent = register(&router, "s1", "terminal", "");
    let (outbox, phone_inbox) = channel();
    let phone = router.phone_link(outbox);
    router.phone_said(
        phone,
        &json::parse(r#"{"type":"open","session":"s1"}"#).unwrap(),
    );
    drain(&phone_inbox);
    router.agent_unlink("s1");
    assert_eq!(kinds(&drain(&phone_inbox)), ["closed", "sessions"]);
}

#[test]
fn a_start_carries_the_session_to_resume_and_refuses_an_odd_one() {
    let router = scratch();
    let (outbox, inbox) = channel();
    let viewer = router.viewer_link(outbox);
    let folder = std::env::temp_dir().display().to_string();
    let asked = |resume: &str| {
        json::parse(&format!(
            r#"{{"type":"start","workspace":"{folder}","resume":"{resume}"}}"#
        ))
        .unwrap()
    };
    let start = router.phone_said(viewer, &asked("s-1")).unwrap();
    assert_eq!((start.phone, start.resume.as_str()), (viewer, "s-1"));
    assert!(router.phone_said(viewer, &asked("../x")).is_none());
    assert_eq!(kinds(&drain(&inbox)), ["sessions", "error"]);
}

#[test]
fn turning_phones_off_closes_the_phones_and_keeps_the_terminals_viewing() {
    let router = scratch();
    let (phone_out, phone_in) = channel();
    let (viewer_out, viewer_in) = channel();
    router.phone_link(phone_out);
    router.viewer_link(viewer_out);
    router.drop_phones();
    assert!(phone_in.try_iter().any(|line| line == CLOSE));
    assert!(viewer_in.try_iter().all(|line| line != CLOSE));
    assert_eq!(router.state().phones.len(), 1);
}
