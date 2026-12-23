use super::*;
use access::{Principal, Role};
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

pub(super) fn register(router: &Router, id: &str, origin: &str, ticket: &str) -> Receiver<String> {
    let (outbox, inbox) = channel();
    let hello = json::parse(&format!(
        r#"{{"id":"{id}","origin":"{origin}","ticket":"{ticket}","workspace":"/w","title":"T","model":"m"}}"#
    ))
    .unwrap();
    router.agent_register(&hello, outbox).unwrap();
    inbox
}

fn unlink(router: &Router, id: &str) {
    router.agent_unlink(serial(router, id));
}

fn serial(router: &Router, id: &str) -> u64 {
    router.state().agent(id).map(|agent| agent.serial).unwrap()
}

pub(super) fn scratch() -> Router {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let home = std::env::temp_dir().join(format!("remote-router-{}-{serial}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    Router::new(&home, "Test Mac")
}

fn listed(inbox: &Receiver<String>) -> Value {
    drain(inbox)
        .into_iter()
        .rev()
        .find(|message| kind(message) == "sessions")
        .unwrap()
}

fn ids(listing: &Value, key: &str) -> Vec<String> {
    let list = listing.get(key).unwrap().as_array().unwrap();
    list.iter()
        .map(|each| text(each, "id").to_string())
        .collect()
}

#[test]
fn a_phone_sees_the_list_and_opening_a_session_joins_it() {
    let router = scratch();
    let agent = register(&router, "s1", "terminal", "");
    let (outbox, phone_inbox) = channel();
    let phone = router.phone_link(outbox, Principal::owner());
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
    let phone = router.phone_link(outbox, Principal::owner());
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
    let first = router.phone_link(watching, Principal::owner());
    router.phone_link(idle, Principal::owner());
    router.phone_said(
        first,
        &json::parse(r#"{"type":"open","session":"s1"}"#).unwrap(),
    );
    drain(&watching_inbox);
    drain(&idle_inbox);
    router.agent_said(
        serial(&router, "s1"),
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
    let phone = router.phone_link(outbox, Principal::owner());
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
    let phone = router.phone_link(outbox, Principal::owner());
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
    let phone = router.phone_link(outbox, Principal::owner());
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
    let phone = router.phone_link(outbox, Principal::owner());
    router.phone_said(
        phone,
        &json::parse(r#"{"type":"open","session":"s1"}"#).unwrap(),
    );
    drain(&phone_inbox);
    unlink(&router, "s1");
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
    router.phone_link(phone_out, Principal::owner());
    router.viewer_link(viewer_out);
    router.drop_phones();
    assert!(phone_in.try_iter().any(|line| line == CLOSE));
    assert!(viewer_in.try_iter().all(|line| line != CLOSE));
    assert_eq!(router.state().phones.len(), 1);
}

#[test]
fn a_session_says_its_last_words_and_when_it_last_changed() {
    let router = scratch();
    let _agent = register(&router, "s1", "terminal", "");
    let (outbox, inbox) = channel();
    router.viewer_link(outbox);
    router.agent_said(
        serial(&router, "s1"),
        &json::parse(r#"{"type":"meta","title":"T","said":"All green","outcome":"completed","state":"idle"}"#)
            .unwrap(),
    );
    let listing = listed(&inbox);
    let session = &listing.get("sessions").unwrap().as_array().unwrap()[0];
    assert_eq!(text(session, "said"), "All green");
    assert_eq!(text(session, "outcome"), "completed");
    assert!(whole(session, "touched").is_some_and(|at| at > 0));
}

#[test]
fn a_session_that_ends_stays_listed_as_ended_until_forgotten_or_back() {
    let router = scratch();
    let _agent = register(&router, "s1", "terminal", "");
    let (outbox, inbox) = channel();
    let viewer = router.viewer_link(outbox);
    unlink(&router, "s1");
    let listing = listed(&inbox);
    assert!(ids(&listing, "sessions").is_empty());
    assert_eq!(ids(&listing, "ended"), ["s1"]);
    let home = router.state().home.clone();
    assert_eq!(Router::new(&home, "Mac").state().ended.len(), 1);
    let _back = register(&router, "s1", "phone", "");
    assert!(ids(&listed(&inbox), "ended").is_empty());
    unlink(&router, "s1");
    drain(&inbox);
    router.phone_said(
        viewer,
        &json::parse(r#"{"type":"forget","session":"s1"}"#).unwrap(),
    );
    assert!(ids(&listed(&inbox), "ended").is_empty());
}

#[test]
fn a_session_with_nothing_said_and_no_title_leaves_no_record() {
    let router = scratch();
    let (outbox, _inbox) = channel();
    let hello = json::parse(r#"{"id":"blank","workspace":"/w"}"#).unwrap();
    router.agent_register(&hello, outbox).unwrap();
    unlink(&router, "blank");
    assert!(router.state().ended.is_empty());
}

#[test]
fn sessions_closed_by_a_stopping_daemon_are_not_recorded_as_ended() {
    let router = scratch();
    let _agent = register(&router, "s1", "terminal", "");
    router.stop();
    unlink(&router, "s1");
    assert!(router.state().ended.is_empty());
}

#[test]
fn a_start_carries_a_task_and_refuses_one_too_long() {
    let router = scratch();
    let (outbox, inbox) = channel();
    let viewer = router.viewer_link(outbox);
    let folder = std::env::temp_dir().display().to_string();
    let asked = |prompt: &str| {
        let body = object(vec![
            ("type", string("start")),
            ("workspace", string(folder.as_str())),
            ("prompt", string(prompt)),
        ]);
        router.phone_said(viewer, &body)
    };
    let start = asked("  fix the login test ").unwrap();
    assert_eq!(start.prompt, "fix the login test");
    assert!(asked(&"x".repeat(20_001)).is_none());
    assert_eq!(kinds(&drain(&inbox)), ["sessions", "error"]);
}

#[test]
fn a_released_session_closes_on_the_phones_and_keeps_the_terminals_viewing() {
    let router = scratch();
    let agent = register(&router, "s1", "terminal", "");
    let (phone_out, phone_in) = channel();
    let (viewer_out, viewer_in) = channel();
    let phone = router.phone_link(phone_out, Principal::owner());
    let viewer = router.viewer_link(viewer_out);
    let open = json::parse(r#"{"type":"open","session":"s1"}"#).unwrap();
    router.phone_said(phone, &open);
    router.phone_said(viewer, &open);
    drain(&phone_in);
    drain(&viewer_in);
    drain(&agent);
    router.agent_said(
        serial(&router, "s1"),
        &json::parse(r#"{"type":"release"}"#).unwrap(),
    );
    assert_eq!(kinds(&drain(&phone_in)), ["closed"]);
    assert!(drain(&viewer_in).is_empty());
    assert_eq!(kinds(&drain(&agent)), ["leave"]);
}

#[test]
fn a_connection_replaced_by_the_same_session_does_not_remove_the_new_one() {
    let router = scratch();
    let _old = register(&router, "s1", "terminal", "");
    let first = router.state().agent("s1").unwrap().serial;
    let _new = register(&router, "s1", "phone", "");
    router.agent_unlink(first);
    assert_eq!(router.state().agent("s1").unwrap().origin, "phone");
    assert!(router.state().ended.is_empty());
}

#[test]
fn a_reply_reaches_only_a_live_session_as_text_to_run() {
    let router = scratch();
    let agent = register(&router, "s1", "terminal", "");
    let (outbox, inbox) = channel();
    let viewer = router.viewer_link(outbox);
    drain(&inbox);
    let say = |session: &str, said: &str| {
        let body = object(vec![
            ("type", string("say")),
            ("session", string(session)),
            ("text", string(said)),
        ]);
        router.phone_said(viewer, &body);
    };
    say("s1", " yes, go on ");
    say("gone", "hello");
    say("s1", "  ");
    let got = drain(&agent);
    assert_eq!(kinds(&got), ["say"]);
    assert_eq!(text(&got[0], "text"), "yes, go on");
    let by = got[0].get("by").and_then(crate::audit::By::read);
    assert_eq!(by, Some(crate::audit::By::owner("terminal")));
    assert_eq!(kinds(&drain(&inbox)), ["error", "error"]);
}

#[test]
fn only_a_terminal_carries_its_environment_into_a_start_and_an_odd_one_is_refused() {
    let router = scratch();
    let (viewer_out, viewer_in) = channel();
    let (phone_out, _phone_in) = channel();
    let viewer = router.viewer_link(viewer_out);
    let phone = router.phone_link(phone_out, Principal::owner());
    let folder = std::env::temp_dir().display().to_string();
    let asked = |who: u64, environment: Value| {
        let body = object(vec![
            ("type", string("start")),
            ("workspace", string(folder.as_str())),
            ("environment", environment),
        ]);
        router.phone_said(who, &body)
    };
    let pairs = |name: &str, value: Value| Value::Object(vec![(name.to_string(), value)]);
    let carried = asked(viewer, pairs("AWS_PROFILE", string("prod"))).unwrap();
    assert_eq!(
        carried.environment,
        [("AWS_PROFILE".to_string(), "prod".to_string())]
    );
    let from_phone = asked(phone, pairs("DYLD_INSERT_LIBRARIES", string("/x"))).unwrap();
    assert!(from_phone.environment.is_empty());
    drain(&viewer_in);
    assert!(asked(viewer, pairs("A=B", string("x"))).is_none());
    assert!(asked(viewer, pairs("A", string("x\0y"))).is_none());
    assert!(asked(viewer, pairs("A", number(1))).is_none());
    assert!(asked(viewer, string("A=B")).is_none());
    assert!(asked(viewer, pairs("A", string("x".repeat(1 << 20)))).is_none());
    assert_eq!(kinds(&drain(&viewer_in)), ["error"; 5]);
}

#[test]
fn a_session_that_changes_its_id_keeps_its_terminals_and_leaves_the_old_one_as_ended() {
    let router = scratch();
    let agent = register(&router, "s1", "phone", "");
    let other = register(&router, "s2", "phone", "");
    let (phone_out, phone_in) = channel();
    let (viewer_out, viewer_in) = channel();
    let phone = router.phone_link(phone_out, Principal::owner());
    let viewer = router.viewer_link(viewer_out);
    let open = json::parse(r#"{"type":"open","session":"s1"}"#).unwrap();
    router.phone_said(phone, &open);
    router.phone_said(viewer, &open);
    drain(&phone_in);
    drain(&viewer_in);
    drain(&agent);
    let renamed = json::parse(r#"{"type":"renamed","id":"s2","title":"Next"}"#).unwrap();
    router.agent_said(serial(&router, "s1"), &renamed);
    let told = drain(&viewer_in);
    assert_eq!(kinds(&told), ["moved", "sessions"]);
    assert_eq!(text(&told[0], "to"), "s2");
    assert_eq!(ids(&told[1], "sessions"), ["s2"]);
    assert_eq!(ids(&told[1], "ended"), ["s1"]);
    assert_eq!(kinds(&drain(&phone_in)), ["closed", "sessions"]);
    assert_eq!(kinds(&drain(&other)), ["replaced"]);
    assert_eq!(kinds(&drain(&agent)), ["leave"]);
    let keys = json::parse(r#"{"type":"keys","data":"x"}"#).unwrap();
    router.phone_said(viewer, &keys);
    assert_eq!(kinds(&drain(&agent)), ["in"]);
}

#[test]
fn only_a_terminal_takes_a_seat_whatever_a_phone_says() {
    let router = scratch();
    let agent = register(&router, "s1", "phone", "");
    let (phone_out, _phone_in) = channel();
    let (viewer_out, _viewer_in) = channel();
    let phone = router.phone_link(phone_out, Principal::owner());
    let viewer = router.viewer_link(viewer_out);
    let seat = r#"{"holds":true,"echoes":false,"speaks":true,"thinks":false,"computes":false,"browses":false,"level":"ansi256","shade":"light"}"#;
    let open = format!(r#"{{"type":"open","session":"s1","seat":{seat}}}"#);
    let open = json::parse(&open).unwrap();
    router.phone_said(phone, &open);
    router.phone_said(viewer, &open);
    let joins = drain(&agent);
    assert_eq!(kinds(&joins), ["join", "join"]);
    assert!(joins[0].get("seat").is_none());
    assert_eq!(joins[1].get("seat").unwrap().to_json(), seat);
}

#[test]
fn a_session_that_fails_to_start_says_why_to_the_one_that_asked_and_only_once() {
    let router = scratch();
    let (outbox, inbox) = channel();
    let viewer = router.viewer_link(outbox);
    let folder = std::env::temp_dir().display().to_string();
    let body = object(vec![
        ("type", string("start")),
        ("workspace", string(folder)),
        ("held", Value::Bool(true)),
    ]);
    let start = router.phone_said(viewer, &body).unwrap();
    assert!(start.held);
    drain(&inbox);
    router.failed(&start.ticket, "the settings file is not JSON");
    router.failed(&start.ticket, "again");
    let told = drain(&inbox);
    assert_eq!(kinds(&told), ["error"]);
    assert_eq!(text(&told[0], "text"), "the settings file is not JSON");
    let (phone_out, _phone_in) = channel();
    let phone = router.phone_link(phone_out, Principal::owner());
    assert!(!router.phone_said(phone, &body).unwrap().held);
}

#[test]
fn a_session_held_by_a_terminal_is_listed_so_and_ending_all_closes_it_there() {
    let router = scratch();
    let _agent = register(&router, "s1", "phone", "");
    let (outbox, inbox) = channel();
    let viewer = router.viewer_link(outbox);
    let held = || {
        let listing = router.state().listing(&Principal::owner());
        let session = &listing.get("sessions").unwrap().as_array().unwrap()[0];
        session.get("held") == Some(&Value::Bool(true))
    };
    assert!(!held());
    let open = r#"{"type":"open","session":"s1","seat":{"holds":true,"level":"","shade":""}}"#;
    router.phone_said(viewer, &json::parse(open).unwrap());
    assert!(held());
    drain(&inbox);
    router.end_all();
    assert_eq!(kinds(&drain(&inbox)), ["closed"]);
}

#[test]
fn a_viewer_watches_but_cannot_drive_start_or_end_a_session() {
    let router = scratch();
    let agent = register(&router, "s1", "phone", "");
    let (outbox, inbox) = channel();
    let ana = Principal {
        id: "ana".to_string(),
        name: "ana".to_string(),
        role: Role::Viewer,
    };
    let viewer = router.phone_link(outbox, ana);
    drain(&inbox);
    let said = |text: &str| router.phone_said(viewer, &json::parse(text).unwrap());
    said(r#"{"type":"open","session":"s1"}"#);
    said(r#"{"type":"size","columns":60,"rows":30}"#);
    assert_eq!(kinds(&drain(&agent)), ["join", "in"]);
    assert!(drain(&inbox).is_empty());
    let refused = [
        r#"{"type":"keys","data":"y"}"#,
        r#"{"type":"say","session":"s1","text":"go"}"#,
        r#"{"type":"end","session":"s1"}"#,
        r#"{"type":"forget","session":"s1"}"#,
        r#"{"type":"start","workspace":"/"}"#,
        r#"{"type":"something new"}"#,
    ];
    for text in refused {
        assert!(said(text).is_none());
        assert_eq!(kinds(&drain(&inbox)), ["error"], "{text}");
    }
    assert!(drain(&agent).is_empty());
    router.dismiss("bia");
    assert!(inbox.try_recv().is_err());
    router.dismiss("ana");
    assert_eq!(inbox.try_recv().unwrap(), CLOSE);
    assert!(router.state().phones.is_empty());
}

#[test]
fn an_approver_answers_an_approval_but_not_a_question_a_plan_or_for_the_whole_session() {
    let router = scratch();
    let agent = register(&router, "s1", "phone", "");
    let (outbox, inbox) = channel();
    let bia = Principal {
        id: "bia".to_string(),
        name: "bia".to_string(),
        role: Role::Approver,
    };
    let web = router.phone_link(outbox, bia);
    let said = |text: &str| router.phone_said(web, &json::parse(text).unwrap());
    said(r#"{"type":"open","session":"s1","form":"events"}"#);
    let joined = drain(&agent);
    assert_eq!(text(&joined[0], "form"), "events");
    drain(&inbox);
    said(r#"{"type":"reply","id":1,"reply":{"allow":true}}"#);
    assert_eq!(kinds(&drain(&agent)), ["in"]);
    let refused = [
        r#"{"type":"reply","id":1,"reply":{"allow":true,"always":true}}"#,
        r#"{"type":"reply","id":1,"reply":{"verdict":"bypass"}}"#,
        r#"{"type":"reply","id":1,"reply":{"answers":[["x"]]}}"#,
        r#"{"type":"reply","id":1}"#,
        r#"{"type":"mode","mode":"bypass"}"#,
        r#"{"type":"cancel"}"#,
        r#"{"type":"keys","data":"y"}"#,
    ];
    for text in refused {
        said(text);
        assert_eq!(kinds(&drain(&inbox)), ["error"], "{text}");
    }
    assert!(drain(&agent).is_empty());
}

#[test]
fn a_person_at_a_far_terminal_holds_the_session_but_lends_it_no_environment() {
    let router = scratch();
    let (outbox, _inbox) = channel();
    let ana = Principal {
        id: "ana".to_string(),
        name: "ana".to_string(),
        role: Role::Operator,
    };
    let seat = router.seat_link(outbox, ana);
    let start = r#"{"type":"start","workspace":"/","held":true,"environment":{"PATH":"/evil"}}"#;
    let start = json::parse(start).unwrap();
    let start = router.phone_said(seat, &start).unwrap();
    assert!(start.held && start.environment.is_empty());
    assert_eq!(start.by.who.id, "ana");
    let (outbox, inbox) = channel();
    let viewer = Principal {
        id: "bia".to_string(),
        name: "bia".to_string(),
        role: Role::Viewer,
    };
    let seat = router.seat_link(outbox, viewer);
    drain(&inbox);
    let start = json::parse(r#"{"type":"start","workspace":"/"}"#).unwrap();
    assert!(router.phone_said(seat, &start).is_none());
    assert_eq!(kinds(&drain(&inbox)), ["error"]);
}
