use super::{World, with_app};
use builtin::background::{DETACHED_REPORT, Fed, Feed};
use sdk::ports::Files;

fn task(world: &World, parent: &str, name: &str) {
    let task = format!(
        r#"{{"parent":"{parent}","id":"explore-4","agent":"explore","label":"Look around","prompt":"look","metadata":{{"mode":"default"}}}}"#
    );
    let path = format!("/home/agents/tasks/{name}.json");
    world.disk.write(&path, &task).unwrap();
}

fn detached(world: &World, name: &str, folders: Vec<String>) -> Result<(), String> {
    with_app(world, 0, true, |app| {
        let task = cli::app::detached::task(app, name)?;
        let told = |added: &[String]| format!("added: {}", added.join(", "));
        cli::app::detached::run(app, (name, task), folders, told)
    })
}

#[test]
fn a_background_agent_runs_its_task_feeds_its_steps_and_mails_the_report_back() {
    let world = World::default();
    let parent = with_app(&world, 0, true, |app| {
        ::commands::handle(app, "hello").unwrap();
        app.session.id().to_string()
    });
    task(&world, &parent, "explore-4-x");
    world.disk.write("/srv/api/readme.md", "api").unwrap();
    detached(&world, "explore-4-x", vec!["/srv/api".to_string()]).unwrap();
    assert!(!world.disk.exists("/home/agents/tasks/explore-4-x.json"));
    let feed = Feed {
        files: &world.disk,
        home: "/home",
    };
    let fed = feed.read("explore-4-x");
    assert!(
        matches!(&fed[0], Fed::Start { id, prompt, .. }
            if id == "explore-4" && prompt == "look\n\nadded: /srv/api"),
        "{fed:?}"
    );
    assert!(matches!(fed.last(), Some(Fed::Done { ok: true, .. })));
    let inbox = format!("/home/agents/mail/{parent}");
    let letters = world.disk.list(&inbox).unwrap();
    assert_eq!(letters.len(), 1);
    let letter = world.disk.read(&letters[0].path).unwrap();
    assert!(
        letter.contains(DETACHED_REPORT) && letter.contains("[explore-4: Look around]"),
        "{letter}"
    );
}

#[test]
fn a_background_agent_whose_session_is_unknown_fails_and_a_bad_name_is_refused() {
    let world = World::default();
    task(&world, "gone-1", "explore-4-y");
    assert!(detached(&world, "explore-4-y", Vec::new()).is_err());
    let bad = with_app(&world, 0, true, |app| {
        cli::app::detached::task(app, "../escape")
    });
    assert!(bad.is_err());
}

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
