use super::{BYPASS, World, all_ok, played};

#[test]
fn metrics_add_up_the_saved_sessions_tools_guardrails_and_tasks() {
    let world = World::default();
    world.disk.output(0, "");
    world.disk.output(3, "");
    all_ok(&played(&world, BYPASS, &["demo guardrails"]));
    all_ok(&played(&world, BYPASS, &["demo edit", "/metrics all"]));
    let shown = world.sink.shown();
    let page = &shown[shown.find("all sessions · 1 sessions · 2 tasks").unwrap()..];
    for expected in [
        "Cache hit rate            —",
        "Steps per task",
        "workspace 1",
        "secrets 1",
        "100.0%  (2/2)",
        "Tool error rate           14.3%  (1/7)",
        "Pull requests opened",
        "Lines of code",
        "not set",
        "Resources",
        "RepoMap",
        "not used",
    ] {
        assert!(page.contains(expected), "{expected}: {page}");
    }
}

#[test]
fn what_was_used_before_a_compaction_stays_in_the_resources() {
    let world = World::default();
    all_ok(&played(
        &world,
        BYPASS,
        &["demo edit", "hello", "/compact", "/metrics all"],
    ));
    let shown = world.sink.shown();
    let resources = &shown[shown.rfind("Resources").unwrap()..];
    let write = resources.lines().find(|line| line.contains("Write"));
    let write = write.unwrap();
    assert!(!write.contains("not used"), "{write}");
}

#[test]
fn a_period_that_is_not_one_says_how_to_write_it() {
    let world = World::default();
    let results = played(&world, 0, &["/metrics week"]);
    assert!(results[0].as_ref().unwrap_err().contains("48h or 14d"));
}
