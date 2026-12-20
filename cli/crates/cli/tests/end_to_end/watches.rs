use super::{App, World, with_app};
use builtin::watches::{Run, Shelf, Trigger, Watch};

const RUN: &str = "0000000000001-0";

fn kept(world: &World, prompt: &str) {
    let shelf = Shelf {
        files: &world.disk,
        home: "/home",
    };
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
    shelf.save(&watch).unwrap();
    let run = Run {
        id: RUN.to_string(),
        ..Run::default()
    };
    shelf.keep_run(&watch.name, &run).unwrap();
}

fn ran(app: &mut App<'_>) -> String {
    let message = cli::watching::first(app, ("cron-planted", RUN)).unwrap();
    ::commands::said(app, &message).unwrap();
    message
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
    kept(&world, "!echo reached");
    with_app(&world, 0, true, ran);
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
    kept(&world, "/plan go");
    let mode = with_app(&world, 0, true, |app| {
        ran(app);
        app.mode.name().to_string()
    });
    assert_ne!(mode, "plan");
    let asked = asked(&world);
    assert!(asked.contains("/plan go"), "{asked}");
}
