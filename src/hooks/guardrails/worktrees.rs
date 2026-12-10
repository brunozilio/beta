use super::workspace::resolve;
use json::Value;
use sdk::{Attempt, Guardrail, Past};

pub const HOME: &str = ".beta";
pub const FOLDER: &str = ".beta/worktrees";
const GIT: [&str; 8] = [
    "worktree",
    "fetch",
    "status",
    "log",
    "diff",
    "show",
    "rev-parse",
    "remote",
];
const SHELL: [char; 9] = [';', '&', '|', '<', '>', '$', '`', '\n', '\\'];

pub struct Worktrees {
    pub checkouts: Vec<String>,
}

fn plain_git(command: &str) -> bool {
    let mut words = command.split_whitespace();
    let git = words.next() == Some("git");
    let known = words.next().is_some_and(|word| GIT.contains(&word));
    git && known && !command.contains(SHELL) && !command.contains("--output")
}

impl Worktrees {
    fn held(&self, path: &str) -> bool {
        let under = |folder: &str, path: &str| path.starts_with(&format!("{folder}/"));
        let own = |checkout: &String| under(&format!("{checkout}/{HOME}"), path);
        let touches =
            |checkout: &String| path == checkout || under(checkout, path) || under(path, checkout);
        !self.checkouts.iter().any(own) && self.checkouts.iter().any(touches)
    }
}

impl Guardrail for Worktrees {
    fn name(&self) -> &'static str {
        "worktree"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if attempt.read_only {
            return Ok(());
        }
        let paths: Vec<String> = attempt
            .paths
            .iter()
            .map(|path| resolve(attempt.root, path))
            .collect();
        if let Some(command) = attempt.args.get("command").and_then(Value::as_str) {
            let root = resolve(attempt.root, "");
            let place = paths.first().unwrap_or(&root);
            if !self.held(place) || plain_git(command) {
                return Ok(());
            }
            return Err(format!(
                "{place} is a main checkout, where only a plain git worktree, fetch, status, log, diff, show, rev-parse or remote command runs; pass `folder` with the task's worktree ({FOLDER}/<task id>), after creating it with `git worktree add {FOLDER}/<task id> -b <task id>`"
            ));
        }
        match paths.iter().find(|path| self.held(path)) {
            None => Ok(()),
            Some(path) => Err(format!(
                "{path} is in a main checkout, which is never edited; run `git worktree add {FOLDER}/<task id> -b <task id>` in the repository and edit the copy inside {FOLDER}/<task id>"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Worktrees;
    use crate::hooks::guardrails::testing::{attempt, edit, read};
    use sdk::Guardrail;

    fn rail() -> Worktrees {
        Worktrees {
            checkouts: vec![
                "/work/app".to_string(),
                "/work/app/services/pay".to_string(),
            ],
        }
    }

    fn edited(path: &str) -> Result<(), String> {
        rail().check(&edit(&[path]).get(), &[])
    }

    fn ran(command: &str, folder: Option<&str>) -> Result<(), String> {
        let args = json::Value::Object(vec![(
            "command".to_string(),
            json::Value::String(command.to_string()),
        )]);
        let folders: Vec<&str> = folder.into_iter().collect();
        rail().check(&attempt("bash", &args.to_json(), &folders).get(), &[])
    }

    #[test]
    fn an_edit_in_the_main_checkout_is_blocked_and_says_how_to_open_a_worktree() {
        let reason = edited("src/main.rs").unwrap_err();
        assert!(reason.contains("git worktree add .beta/worktrees/<task id>"));
        assert!(edited("/work/app/README.md").is_err());
        assert!(edited("services/pay/src/lib.rs").is_err());
    }

    #[test]
    fn an_edit_inside_a_worktree_or_the_harness_folder_passes() {
        assert!(edited(".beta/worktrees/ABC-1/src/main.rs").is_ok());
        assert!(edited("/work/app/.beta/worktrees/ABC-1/README.md").is_ok());
        assert!(edited("services/pay/.beta/worktrees/ABC-1/src/lib.rs").is_ok());
        assert!(edited(".beta/.gitignore").is_ok());
    }

    #[test]
    fn a_way_back_out_of_a_worktree_is_still_the_main_checkout() {
        assert!(edited(".beta/worktrees/ABC-1/../../../src/main.rs").is_err());
    }

    #[test]
    fn reading_the_main_checkout_is_never_blocked() {
        assert!(rail().check(&read(&["src/main.rs"]).get(), &[]).is_ok());
    }

    #[test]
    fn a_folder_that_is_no_checkout_is_edited_and_commanded_freely() {
        let rail = Worktrees {
            checkouts: Vec::new(),
        };
        assert!(rail.check(&edit(&["notes.md"]).get(), &[]).is_ok());
        let command = attempt("bash", r#"{"command":"rm -rf build"}"#, &[]);
        assert!(rail.check(&command.get(), &[]).is_ok());
    }

    #[test]
    fn a_command_runs_in_a_worktree_and_not_in_the_main_checkout() {
        assert!(ran("make test", Some(".beta/worktrees/ABC-1")).is_ok());
        assert!(ran("make test", Some("services/pay/.beta/worktrees/ABC-1")).is_ok());
        let reason = ran("make test", None).unwrap_err();
        assert!(reason.contains("pass `folder`"));
        assert!(ran("sed -i s/a/b/ src/main.rs", Some("services/pay")).is_err());
        assert!(ran("ls", Some("/work")).is_err());
    }

    #[test]
    fn only_a_plain_harmless_git_command_runs_in_the_main_checkout() {
        for command in [
            "git worktree add .beta/worktrees/ABC-1 -b ABC-1 origin/develop",
            "git fetch",
            "git status",
            "git log --oneline -5",
        ] {
            assert!(ran(command, None).is_ok(), "{command}");
        }
        for command in [
            "git checkout -- .",
            "git reset --hard",
            "git fetch && rm -rf src",
            "git status; make",
            "git log > src/main.rs",
            "git diff --output=src/main.rs",
            "git log $(rm x)",
            "gitx status",
        ] {
            assert!(ran(command, None).is_err(), "{command}");
        }
    }
}
