use super::{World, all_ok, played, with_app};
use ::commands::handle;
use sdk::ports::Files;

#[test]
fn commands_answer_and_wrong_input_says_what_to_type() {
    let world = World::default();
    let results = played(
        &world,
        0,
        &[
            "/status",
            "/skills",
            "/context",
            "/connect",
            "/clear",
            "/effort high",
            "/nope",
            "/model nobody:x",
            "/status",
        ],
    );
    all_ok(&results[..5]);
    for unknown in [5, 6] {
        assert!(results[unknown].as_ref().unwrap_err().contains("Type /"));
    }
    assert!(results[7].as_ref().unwrap_err().contains("use one of"));
    all_ok(&results[8..]);
    let shown = world.sink.text();
    for expected in [
        "/commit",
        "mock:demo",
        "effort     medium",
        "copilot",
        "Context usage",
        "System prompt:",
        "Free space:",
    ] {
        assert!(shown.contains(expected), "{expected}: {shown}");
    }
}

#[test]
fn model_without_arguments_opens_its_steps_and_leaving_them_changes_nothing() {
    let world = World::default();
    all_ok(&played(&world, 0, &["/model"]));
    assert!(!world.sink.text().contains("set to"));
    let left = with_app(&world, 0, true, |app| {
        handle(app, "/status").unwrap();
        let before = app.leaving;
        handle(app, "/exit").unwrap();
        (before, app.leaving)
    });
    assert_eq!(left, (false, true));
}

#[test]
fn the_small_model_is_chosen_by_name_and_off_returns_to_the_provider_default() {
    let world = World::default();
    let results = played(
        &world,
        0,
        &[
            "/model small mock:demo",
            "/model small off",
            "/model small nobody:x",
        ],
    );
    all_ok(&results[..2]);
    assert!(results[2].as_ref().unwrap_err().contains("use one of"));
    let shown = world.sink.text();
    assert!(
        shown.contains("The small model is now mock:demo"),
        "{shown}"
    );
    assert!(
        shown.contains("The small model is now provider default"),
        "{shown}"
    );
    let saved = world.disk.read("/home/config.json").unwrap();
    assert!(saved.contains("\"small_model\":\"\""), "{saved}");
    assert!(!saved.contains("large_model"), "{saved}");
}

#[test]
fn status_shows_what_the_session_spent_in_total_and_by_part() {
    let world = World::default();
    all_ok(&played(&world, 0, &["/status", "hello", "/status"]));
    let shown = world.sink.text();
    assert!(shown.contains("usage      no calls yet"), "{shown}");
    assert!(shown.contains("usage      1 call · "), "{shown}");
    assert!(shown.contains("main  1 call · "), "{shown}");
}

#[test]
fn changing_the_model_of_a_conversation_under_way_says_the_cache_does_not_follow() {
    let world = World::default();
    let note = "reads the whole conversation again on mock:other";
    all_ok(&played(
        &world,
        0,
        &["/model mock:other", "/model mock:demo"],
    ));
    assert!(!world.sink.text().contains("reads the whole conversation"));
    all_ok(&played(
        &world,
        0,
        &["hello", "/model mock:demo", "/model mock:other"],
    ));
    let shown = world.sink.text();
    assert_eq!(
        shown.matches("reads the whole conversation").count(),
        1,
        "{shown}"
    );
    assert!(shown.contains(note), "{shown}");
}
