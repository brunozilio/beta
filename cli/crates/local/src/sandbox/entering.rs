use super::ending::Beyond;
use super::shared::LAY;
use std::process::Command;

const ENTER: &str =
    "echo $$ > \"/tmp/.run-$RUN_ID\"; exec \"$(command -v bash || echo sh)\" -c \"$0\" sh \"$1\"";

pub fn inside(
    (runtime, container, run): (&str, &str, &str),
    (script, command): (&str, &str),
    (folder, env): (&str, &[(&str, &str)]),
) -> (Command, Beyond) {
    let mut inside = Command::new(runtime);
    inside.args(["exec", "-i", "-w", folder]);
    inside.args(["-e", &format!("RUN_ID={run}")]);
    for (name, value) in env {
        inside.args(["-e", name]).env(name, value);
    }
    let entered = format!("{LAY}{ENTER}");
    inside.args([container, "sh", "-c", &entered, script, command]);
    let beyond = Beyond {
        runtime: runtime.to_string(),
        container: container.to_string(),
        run: run.to_string(),
    };
    (inside, beyond)
}
