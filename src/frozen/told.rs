use super::restore::Restore;
use super::seen::Found;
use sdk::hook::HookResult;

pub const RESTORING: &str = "A command changed frozen acceptance tests: {}. They are being restored from git now, and the agent was told to restore what git cannot; check them with git before trusting a green run.";
pub const TOLD: &str = "A command changed frozen acceptance tests: {}. The agent was told to restore them and to tell you; check them with git before trusting a green run.";
pub const RESTORED: &str = "Frozen acceptance tests are back as they were: {}.";

const BY_HAND: &str = "`git checkout HEAD -- <path>` run in its worktree, the one change to a frozen file that is let through";

fn shown(template: &str, paths: &str) -> String {
    template.replacen("{}", paths, 1)
}

fn asked(found: &Found, restore: &Restore) -> String {
    let left: Vec<&str> = found
        .changed
        .iter()
        .filter(|path| !restore.paths.contains(path))
        .map(String::as_str)
        .collect();
    let rest = match left.is_empty() {
        true => String::new(),
        false => format!(
            " Git cannot put back {} that way: put each one back yourself with {BY_HAND}, before anything else.",
            left.join(", ")
        ),
    };
    format!(
        " The program was asked to put {} back from git by itself, with `{}`; do not run that again. After your next command you are told which are back as they were.{rest} Tell the person which command changed which file. A file said to differ still is yours to put back with {BY_HAND}, and if it does not come back that way, stop the task and tell the person; never go on while a frozen test differs.",
        restore.paths.join(", "),
        restore.command
    )
}

fn stop(found: &Found, restore: Option<&Restore>) -> String {
    let rest = match restore {
        Some(restore) => asked(found, restore),
        None => format!(
            " Before anything else, put each one back exactly as it was with {BY_HAND}, and tell the person which command changed which file. If a file does not come back that way, stop the task and tell the person; never go on while a frozen test differs."
        ),
    };
    format!(
        "STOP. After the command you just ran, what is frozen is no longer as it was: {}. These are acceptance tests the QA approved, or the list that freezes them, and only a person changes them.{rest}",
        found.changed.join(", ")
    )
}

pub fn told(found: &Found, restore: Option<&Restore>) -> HookResult {
    let (changed, restored) = (found.changed.join(", "), found.restored.join(", "));
    let (context, show) = match (found.changed.is_empty(), found.restored.is_empty()) {
        (true, true) => return HookResult::default(),
        (true, false) => (
            format!("Restored as frozen: {restored}. Go on."),
            shown(RESTORED, &restored),
        ),
        (false, _) => {
            let template = restore.map_or(TOLD, |_| RESTORING);
            (stop(found, restore), shown(template, &changed))
        }
    };
    HookResult {
        context: Some(context),
        show: Some(show),
        run: restore.map(Restore::work).into_iter().collect(),
        ..HookResult::default()
    }
}

#[cfg(test)]
mod tests;
