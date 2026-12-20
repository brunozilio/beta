use super::super::{Router, tests as router};
use crate::daemon::team::Team;
use crate::value::{kind, text};
use access::{Principal, Role};
use json::Value;
use std::sync::mpsc::{Receiver, channel};

fn person(name: &str, role: Role) -> Principal {
    Principal {
        id: format!("sso:{name}"),
        name: name.to_string(),
        role,
    }
}

fn join(router: &Router, name: &str, role: Role) -> (u64, Receiver<String>) {
    let (outbox, inbox) = channel();
    (router.phone_link(outbox, person(name, role)), inbox)
}

fn listed(inbox: &Receiver<String>) -> Vec<String> {
    let lines: Vec<Value> = inbox
        .try_iter()
        .filter_map(|line| json::parse(&line).ok())
        .collect();
    let last = lines.iter().rev().find(|each| kind(each) == "sessions");
    let sessions = last.unwrap().get("sessions").unwrap().as_array().unwrap();
    sessions
        .iter()
        .map(|each| text(each, "id").to_string())
        .collect()
}

fn shared() -> (Router, String) {
    let router = router::scratch();
    let home = router.state().home.clone();
    let folder = home.join("projects");
    std::fs::create_dir_all(&folder).unwrap();
    let folder = folder.to_string_lossy().into_owned();
    router.state().team = Team {
        private: true,
        folders: vec![folder.clone()],
    };
    (router, folder)
}

fn say(router: &Router, phone: u64, text: &str) -> Option<super::super::Start> {
    router.phone_said(phone, &json::parse(text).unwrap())
}

#[test]
fn on_a_shared_server_each_person_reaches_only_their_own_sessions_and_an_admin_all() {
    let (router, folder) = shared();
    let (ana, ana_in) = join(&router, "ana", Role::Operator);
    let (bia, bia_in) = join(&router, "bia", Role::Operator);
    let (_, boss_in) = join(&router, "boss", Role::Admin);
    let start = format!(r#"{{"type":"start","workspace":"{folder}","prompt":"go"}}"#);
    let ticket = say(&router, ana, &start).unwrap().ticket;
    let agent = router::register(&router, "s1", "phone", &ticket);
    assert_eq!(listed(&ana_in), ["s1"]);
    assert!(listed(&bia_in).is_empty());
    assert_eq!(listed(&boss_in), ["s1"]);
    for text in [
        r#"{"type":"open","session":"s1","form":"events"}"#,
        r#"{"type":"say","session":"s1","text":"hi"}"#,
        r#"{"type":"end","session":"s1"}"#,
        &start.replace("\"prompt\"", "\"resume\":\"s1\",\"prompt\""),
    ] {
        assert!(say(&router, bia, text).is_none());
        let told = bia_in.try_iter().last().unwrap();
        assert!(told.contains("That session is gone"), "{told}");
    }
    assert!(agent.try_recv().is_err());
    let renamed = json::parse(r#"{"type":"renamed","id":"s2"}"#).unwrap();
    let serial = router.state().agent("s1").unwrap().serial;
    router.agent_said(serial, &renamed);
    assert_eq!(listed(&ana_in), ["s2"]);
    assert!(listed(&bia_in).is_empty());
    let again = Router::new(&router.state().home.clone(), "Test");
    assert_eq!(again.state().owners.of("s2"), Some("sso:ana"));
}

#[test]
fn an_operator_of_a_shared_server_cannot_leave_its_folders_or_change_it() {
    let (router, folder) = shared();
    let (ana, inbox) = join(&router, "ana", Role::Operator);
    let start = |folder: &str, prompt: &str| {
        let text = format!(r#"{{"type":"start","workspace":"{folder}","prompt":"{prompt}"}}"#);
        say(&router, ana, &text).map(|start| start.ticket)
    };
    let home = router.state().home.to_string_lossy().into_owned();
    for (folder, prompt) in [
        ("/", "go"),
        (home.as_str(), "go"),
        (folder.as_str(), "/plugins install evil/x"),
        (folder.as_str(), "  /add-dir /"),
        (folder.as_str(), "/resume s9"),
        (folder.as_str(), "/"),
    ] {
        assert!(start(folder, prompt).is_none(), "{folder} {prompt}");
    }
    let ticket = start(&folder, "/compact").unwrap();
    let agent = router::register(&router, "s1", "phone", &ticket);
    for text in [
        r#"{"type":"open","session":"s1"}"#,
        r#"{"type":"keys","data":"/plugins"}"#,
        r#"{"type":"say","session":"s1","text":"/provider"}"#,
    ] {
        inbox.try_iter().count();
        say(&router, ana, text);
        assert!(inbox.try_iter().last().unwrap().contains("error"), "{text}");
    }
    assert!(agent.try_recv().is_err());
    say(
        &router,
        ana,
        r#"{"type":"say","session":"s1","text":"look at a/b"}"#,
    );
    assert!(agent.try_recv().unwrap().contains("look at a/b"));
}

#[test]
fn a_server_that_is_not_shared_changes_nothing_for_an_operator() {
    let router = router::scratch();
    let _agent = router::register(&router, "s1", "terminal", "");
    let (ana, inbox) = join(&router, "ana", Role::Operator);
    assert_eq!(listed(&inbox), ["s1"]);
    assert!(say(&router, ana, r#"{"type":"start","workspace":"/"}"#).is_some());
}
