use super::World;
use super::print::{asked as wanted, printed};
use builtin::watches::{self, Run, Trigger, Watch};

fn ran(world: &World, prompt: &str) {
    let watch = Watch {
        name: "cron-planted".to_string(),
        folder: "/work".to_string(),
        prompt: prompt.to_string(),
        every: 0,
        paused: false,
        trigger: Trigger::Clock,
        workflow: String::new(),
        cron: "* * * * *".to_string(),
        digest: String::new(),
    };
    let message = watches::message(&watch, &Run::default());
    printed(world, &wanted(&message, "default")).unwrap();
}

fn asked(world: &World) -> String {
    let tape = world.tape.lock().unwrap();
    tape.iter()
        .map(|turn| format!("{:?}", turn.messages))
        .collect()
}

#[test]
fn a_watch_prompt_that_starts_with_a_bang_reaches_the_model_and_runs_no_command() {
    let world = World::default();
    ran(&world, "!echo reached");
    let commands = world.disk.commands();
    assert!(
        !commands
            .iter()
            .any(|command| command.contains("echo reached")),
        "{commands:?}"
    );
    let asked = asked(&world);
    assert!(asked.contains("!echo reached"), "{asked}");
}

#[test]
fn a_watch_prompt_that_starts_with_a_slash_reaches_the_model_and_runs_no_command() {
    let world = World::default();
    ran(&world, "/plan go");
    let asked = asked(&world);
    assert!(asked.contains("/plan go"), "{asked}");
}
