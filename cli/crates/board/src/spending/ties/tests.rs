use super::{Tie, Ties, people};
use crate::card::Card;
use crate::spending::line::{From, Key, Session};
use crate::testing::parsed;
use crate::value::string;
use std::path::Path;

fn card(id: &str, role: &str) -> Card {
    let owner = format!(r#"{{"id":"ana","name":"Ana Souza","role":"{role}"}}"#);
    let mut card = Card::blank(id, vec![("session", string("9-now"))]);
    card.set("owner", parsed(&owner));
    card.say("worktree", "/h/board/tasks/task-one");
    card.say("project", "pay");
    card.set(
        "spent",
        parsed(r#"{"sessions":[{"id":"1-old","input":3}]}"#),
    );
    card
}

fn at(root: &str) -> Session {
    Session {
        root: root.to_string(),
        ..Session::default()
    }
}

fn tied<T>(cards: &[Card], work: impl FnOnce(&Ties) -> T) -> T {
    let places = (Path::new("/h"), Path::new("/h/board/tasks"));
    work(&Ties::new(cards, &["bia"], places))
}

#[test]
fn a_session_is_tied_by_its_name_or_its_folder_and_never_guessed() {
    tied(&[card("c1", "operator")], |ties| {
        let anywhere = at("/elsewhere");
        assert_eq!(ties.of("9-now", &anywhere), Tie::Task(0));
        assert_eq!(ties.of("1-old", &anywhere), Tie::Task(0));
        let rewound = at("/h/board/tasks/task-one/repo");
        assert_eq!(ties.of("5-x", &rewound), Tie::Task(0));
        let gone = at("/h/board/tasks/task-gone");
        assert_eq!(ties.of("5-x", &gone), Tie::Deleted);
        assert_eq!(ties.of("5-x", &anywhere), Tie::Apart);
        assert_eq!(ties.of("", &at("")), Tie::Apart);
        assert_eq!(
            (ties.squad(Tie::Task(0)), ties.squad(Tie::Apart)),
            ("pay", "-")
        );
    });
}

#[test]
fn the_person_is_the_owner_of_the_task_else_who_the_call_names_else_nobody() {
    let room = crate::owners::Owner {
        id: "bia".into(),
        manages: false,
        runs_it: false,
    };
    let room = room.folder(Path::new("/h")).join("room");
    tied(&[card("c1", "operator")], |ties| {
        let named = Key {
            by: "cid".into(),
            ..Key::default()
        };
        let none = Key::default();
        assert_eq!(ties.person(Tie::Task(0), &at(""), &named), "ana");
        assert_eq!(ties.person(Tie::Deleted, &at(""), &named), "cid");
        assert_eq!(ties.person(Tie::Deleted, &at(""), &none), "-");
        let room = at(&room.to_string_lossy());
        assert_eq!(ties.person(Tie::Apart, &room, &none), "bia");
    });
}

#[test]
fn an_account_not_recorded_stays_unknown_but_for_the_owner_who_has_only_the_servers() {
    let from = |role: &str, from: From| {
        let key = Key {
            from,
            ..Key::default()
        };
        tied(&[card("c1", role)], |ties| ties.from(Tie::Task(0), &key))
    };
    assert_eq!(from("operator", From::Unknown), From::Unknown);
    assert_eq!(from("owner", From::Unknown), From::Server);
    assert_eq!(from("operator", From::Own), From::Own);
    let cards = [card("c1", "operator")];
    assert_eq!(people(&cards).get("ana"), Some(&"Ana Souza"));
}
