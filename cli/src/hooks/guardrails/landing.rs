use super::linked::other;
use super::operands::{plain, written};
use super::workspace::{resolve, scratch, within};
use sdk::Attempt;

const MADE: [&str; 9] = [
    "rm", "rmdir", "unlink", "mkdir", "touch", "chmod", "chown", "ln", "shred",
];
const DEVICES: [&str; 4] = ["/dev/null", "/dev/stdout", "/dev/stderr", "/dev/tty"];

fn changed(name: &str, rest: &[String]) -> Vec<String> {
    match MADE.contains(&name) {
        true => plain(rest).into_iter().cloned().collect(),
        false => other(name, rest),
    }
}

pub(crate) fn landing(attempt: &Attempt, command: &str) -> bool {
    let root = resolve(attempt.root, "");
    let place = attempt
        .paths
        .first()
        .map_or(root.clone(), |path| resolve(&root, path));
    written(command, true, changed).iter().all(|target| {
        let whole = resolve(&place, target);
        let home = target.starts_with('~');
        !home && (within(&root, &whole) || scratch(&whole) || DEVICES.contains(&whole.as_str()))
    })
}
