use super::{World, with_app};

#[test]
fn a_waiting_session_wakes_for_a_letter_from_another_session() {
    let world = World::default();
    let seen = with_app(&world, 0, true, |app| {
        let mail = builtin::mail::Mail {
            files: &world.disk,
            home: "/home",
        };
        assert!(mail.open(app.session.id()));
        assert!(!app.session.waiting());
        let letter = builtin::mail::Letter {
            from: "100-aaaaaa".to_string(),
            text: "review is done".to_string(),
            outside: false,
        };
        mail.send(&letter, app.session.id(), "1-a").unwrap();
        assert!(app.session.waiting());
        app.session.wake("Woken up.").unwrap();
        format!("{:?}", app.session.messages()[0].blocks)
    });
    assert!(
        seen.contains("Woken up.") && seen.contains("review is done"),
        "{seen}"
    );
}
