use super::{reached, unowned};
use access::{Principal, Role};
use builtin::store::Personal;
use builtin::tools::connector::service;
use remote::audit::By;

fn by(id: &str, role: Role) -> By {
    let who = Principal {
        id: id.to_string(),
        name: id.to_string(),
        role,
    };
    By { who, via: "phone" }
}

fn session(manages: bool) -> Personal {
    Personal {
        id: "ana".to_string(),
        manages,
        ..Personal::default()
    }
}

#[test]
fn only_whoever_opened_a_session_changes_its_accounts() {
    let ana = session(false);
    let at = |by: &By| reached(Some(&ana), by);
    assert_eq!(at(&by("ana", Role::Operator)), (true, false));
    assert_eq!(at(&by("bob", Role::Operator)), (true, true));
    assert_eq!(at(&by("eve", Role::Admin)), (true, true));
    assert_eq!(at(&By::itself("agent", "agent")), (true, false));
}

#[test]
fn an_operator_in_the_session_of_whoever_manages_the_server_does_not_manage_it() {
    let managing = session(true);
    assert_eq!(
        reached(Some(&managing), &by("ana", Role::Admin)),
        (false, false)
    );
    assert_eq!(
        reached(Some(&managing), &by("bob", Role::Operator)),
        (true, true)
    );
    assert_eq!(reached(None, &by("bob", Role::Operator)), (true, true));
    assert_eq!(reached(None, &by("eve", Role::Admin)), (false, false));
    assert_eq!(reached(None, &By::owner("terminal")), (false, false));
}

#[test]
fn a_person_s_session_reaches_their_own_browser_and_never_the_server_owner_s() {
    let read = |tools: bool| {
        let given = format!(r#"{{"id":"ana","folder":"/p/ana","tools":{tools}}}"#);
        builtin::store::Personal::read(&given).unwrap()
    };
    let lent = super::browser_home(Some(&read(true)), "/home");
    assert_eq!(lent, Some(browser::Home::lent("/p/ana".as_ref())));
    assert_eq!(super::browser_home(Some(&read(false)), "/home"), None);
    let unread = builtin::store::Personal::default();
    assert_eq!(super::browser_home(Some(&unread), "/home"), None);
    let own = Some(browser::Home::own("/home".as_ref()));
    assert_eq!(super::browser_home(None, "/home"), own);
}

#[test]
fn a_service_is_the_server_s_unless_the_person_s_own_is_the_one_in_use() {
    let files = testkit::Memory::default();
    let entry = r#"{"name":"jira","url":"https://jira.test"}"#;
    let config = format!(r#"{{"connectors":[{entry}]}}"#);
    sdk::ports::Files::write(&files, "/own/config.json", &config).unwrap();
    let person = |tools: bool| Personal {
        folder: "/own".to_string(),
        tools,
        ..Personal::default()
    };
    let jira = service(&json::parse(entry).unwrap(), &files).unwrap();
    let lent = |tools: bool| {
        let person = person(tools);
        unowned(
            &person,
            &person.store(&files, "/home"),
            std::slice::from_ref(&jira),
        )
    };
    assert!(lent(true).is_empty());
    assert_eq!(lent(false), ["jira"]);
}
