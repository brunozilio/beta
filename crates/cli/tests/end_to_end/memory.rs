use super::{World, all_ok, played, with_app};
use sdk::ports::Files;

fn memory() -> String {
    toolbox::brand::fill("/work/{folder}/memory")
}

#[test]
fn memory_without_a_screen_opens_nothing_and_writes_nothing() {
    let world = World::default();
    all_ok(&played(&world, 0, &["/memory"]));
    assert!(!world.disk.exists(&format!("{}/MEMORY.md", memory())));
}

#[test]
fn the_consolidation_skill_is_for_the_agent_and_never_a_command() {
    let world = World::default();
    let found = with_app(&world, 0, true, |app| {
        let listed = app
            .session
            .skills()
            .iter()
            .any(|(name, _)| *name == "consolidate-memory");
        (listed, app.session.skill("consolidate-memory").is_some())
    });
    assert_eq!(found, (false, false));
    let results = played(&world, 0, &["/consolidate-memory"]);
    assert!(results[0].as_ref().unwrap_err().contains("Type /"));
}

#[test]
fn a_due_consolidation_that_cannot_start_leaves_the_count_and_a_switched_off_one_counts_nothing() {
    let world = World::default();
    let marker = format!("{}/.consolidated", memory());
    world
        .disk
        .write(&format!("{}/MEMORY.md", memory()), "- [A](a.md) — a")
        .unwrap();
    world
        .disk
        .write(&marker, r#"{"at":-100000000000,"sessions":4}"#)
        .unwrap();
    with_app(&world, 0, true, ::commands::consolidate);
    assert_eq!(
        world.disk.read(&marker).unwrap(),
        r#"{"at":-100000000000,"sessions":4}"#
    );
    with_app(&world, 0, true, |app| {
        app.session
            .set_section("auto_consolidate", Some(json::Value::Bool(false)))
            .unwrap();
        ::commands::consolidate(app);
    });
    assert_eq!(
        world.disk.read(&marker).unwrap(),
        r#"{"at":-100000000000,"sessions":4}"#
    );
}
