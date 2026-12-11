use super::exceptions::{self, Exception};
use super::workspace::resolve;
use json::Value;
use sdk::ports::Files;
use sdk::{Attempt, Guardrail, Past};
use std::sync::{Mutex, PoisonError};

pub const IGNORED: &str = "/*\n!/settings.json\n!/hooks\n!/skills\n!/agents\n";
const CONFIG: [&str; 5] = [
    "settings.json",
    "settings.local.json",
    "hooks",
    "skills",
    "agents",
];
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
const SUBMODULE: [&str; 3] = ["--init", "--recursive", "--remote"];
const SHELL: [char; 9] = [';', '&', '|', '<', '>', '$', '`', '\n', '\\'];

pub struct Worktrees {
    checkouts: Vec<String>,
    team: Vec<Exception>,
    own: Mutex<Vec<Exception>>,
}

fn plain_git(command: &str) -> bool {
    if command.contains(SHELL) || command.contains("--output") {
        return false;
    }
    let words: Vec<&str> = command.split_whitespace().collect();
    match words.as_slice() {
        ["git", "submodule", "status", ..] => true,
        ["git", "submodule", "update", rest @ ..] => rest
            .iter()
            .all(|word| SUBMODULE.contains(word) || !word.starts_with('-')),
        ["git", known, ..] => GIT.contains(known),
        _ => false,
    }
}

pub fn keep_out_of_git(files: &dyn Files, root: &str) {
    let root = root.trim_end_matches('/');
    let ignore = format!("{root}/{}/.gitignore", sys::brand::folder());
    let stale = files.read(&ignore).is_ok_and(|text| text.trim() == "*");
    if stale || !files.exists(&ignore) {
        let _ = files.write(&ignore, IGNORED);
    }
}

pub fn worktrees() -> String {
    format!("{}/worktrees", sys::brand::folder())
}

fn under(folder: &str, path: &str) -> bool {
    path.starts_with(&format!("{folder}/"))
}

impl Worktrees {
    pub fn new(checkouts: Vec<String>, config: &Value) -> Worktrees {
        Worktrees {
            checkouts,
            team: exceptions::team(config),
            own: Mutex::new(exceptions::personal(config)),
        }
    }

    fn excepted(&self, path: &str) -> bool {
        let own = self.own.lock().unwrap_or_else(PoisonError::into_inner);
        let all = self.team.iter().chain(own.iter());
        all.into_iter()
            .any(|each| each.covers(&self.checkouts, path))
    }

    fn held(&self, path: &str) -> bool {
        let home = sys::brand::folder();
        let own = |checkout: &String| under(&format!("{checkout}/{home}"), path);
        let touches =
            |checkout: &String| path == checkout || under(checkout, path) || under(path, checkout);
        !self.checkouts.iter().any(own) && self.checkouts.iter().any(touches)
    }

    fn configures(&self, path: &str) -> bool {
        let home = sys::brand::folder();
        self.checkouts.iter().any(|checkout| {
            CONFIG.iter().any(|name| {
                let kept = format!("{checkout}/{home}/{name}");
                path == kept || under(&kept, path) || under(path, &kept)
            })
        })
    }
}

impl Guardrail for Worktrees {
    fn name(&self) -> &'static str {
        "worktree"
    }

    fn configure(&self, config: &Value) {
        let mut own = self.own.lock().unwrap_or_else(PoisonError::into_inner);
        *own = exceptions::personal(config);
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
        let folder = worktrees();
        if let Some(command) = attempt.args.get("command").and_then(Value::as_str) {
            let root = resolve(attempt.root, "");
            let place = paths.first().unwrap_or(&root);
            let held = self.held(place) || self.configures(place);
            if !held || plain_git(command) {
                return Ok(());
            }
            return Err(format!(
                "{place} is a main checkout, where only a plain git worktree, fetch, status, log, diff, show, rev-parse, remote, submodule status or submodule update --init --remote command runs; pass `folder` with the task's worktree ({folder}/<task id>), after creating it with `git worktree add {folder}/<task id> -b <task id>`"
            ));
        }
        if let Some(path) = paths.iter().find(|path| self.configures(path)) {
            return Err(format!(
                "{path} is the configuration of the harness in a main checkout (settings, hooks, skills, agents), which the agent never changes there; change it in a worktree ({folder}/<task id>) and through a pull request, or ask the person"
            ));
        }
        match paths
            .iter()
            .find(|path| self.held(path) && !self.excepted(path))
        {
            None => Ok(()),
            Some(path) => Err(format!(
                "{path} is in a main checkout, which is never edited; run `git worktree add {folder}/<task id> -b <task id>` in the repository and edit the copy inside {folder}/<task id>, or ask the person to add it to the worktree exceptions in /config"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Worktrees;
    use crate::hooks::guardrails::testing::{attempt, edit, read};
    use sdk::Guardrail;

    const CHECKOUTS: [&str; 2] = ["/work/app", "/work/app/services/pay"];

    fn rail() -> Worktrees {
        Worktrees::new(CHECKOUTS.map(str::to_string).to_vec(), &json::Value::Null)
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
        assert!(reason.contains(&sys::brand::fill(
            "git worktree add {folder}/worktrees/<task id>"
        )));
        assert!(edited("/work/app/README.md").is_err());
        assert!(edited("services/pay/src/lib.rs").is_err());
    }

    #[test]
    fn an_edit_inside_a_worktree_or_the_harness_folder_passes() {
        assert!(edited(&sys::brand::fill("{folder}/worktrees/ABC-1/src/main.rs")).is_ok());
        assert!(
            edited(&sys::brand::fill(
                "/work/app/{folder}/worktrees/ABC-1/README.md"
            ))
            .is_ok()
        );
        assert!(
            edited(&sys::brand::fill(
                "services/pay/{folder}/worktrees/ABC-1/src/lib.rs"
            ))
            .is_ok()
        );
        assert!(edited(&sys::brand::fill("{folder}/.gitignore")).is_ok());
        assert!(
            edited(&sys::brand::fill(
                "{folder}/worktrees/ABC-1/{folder}/settings.json"
            ))
            .is_ok()
        );
    }

    #[test]
    fn the_harness_configuration_of_a_main_checkout_is_never_edited_by_the_agent() {
        for path in [
            &sys::brand::fill("{folder}/settings.json"),
            &sys::brand::fill("{folder}/settings.local.json"),
            &sys::brand::fill("{folder}/hooks/check.sh"),
            &sys::brand::fill("{folder}/skills/spec/SKILL.md"),
            &sys::brand::fill("services/pay/{folder}/agents/reviewer.md"),
            &sys::brand::fill("{folder}/hooks"),
        ] {
            let reason = edited(path).unwrap_err();
            assert!(reason.contains("through a pull request"), "{path}");
        }
        assert!(ran("rm -rf hooks", Some(&sys::brand::fill("{folder}"))).is_err());
        assert!(ran("chmod +x x.sh", Some(&sys::brand::fill("{folder}/hooks"))).is_err());
    }

    #[test]
    fn a_way_back_out_of_a_worktree_is_still_the_main_checkout() {
        assert!(
            edited(&sys::brand::fill(
                "{folder}/worktrees/ABC-1/../../../src/main.rs"
            ))
            .is_err()
        );
    }

    #[test]
    fn an_exception_lets_its_paths_be_edited_and_nothing_else() {
        let config = json::parse(
            r#"{"worktree_exceptions":["test.txt",{"folder":"/work/app/services/pay","pattern":"docs/**"}]}"#,
        )
        .unwrap();
        let rail = Worktrees::new(CHECKOUTS.map(str::to_string).to_vec(), &config);
        let edited = |path: &str| rail.check(&edit(&[path]).get(), &[]);
        assert!(edited("test.txt").is_ok());
        assert!(edited("services/pay/docs/api.md").is_ok());
        assert!(edited("docs/api.md").is_err());
        assert!(edited("src/main.rs").is_err());
        let settings = sys::brand::fill("{folder}/settings.json");
        let all = json::parse(r#"{"worktree_exceptions":["**"]}"#).unwrap();
        let open = Worktrees::new(CHECKOUTS.map(str::to_string).to_vec(), &all);
        assert!(open.check(&edit(&[&settings]).get(), &[]).is_err());
        let args = r#"{"command":"rm test.txt"}"#;
        assert!(open.check(&attempt("bash", args, &[]).get(), &[]).is_err());
    }

    #[test]
    fn the_personal_exceptions_change_at_once_and_the_team_ones_stay() {
        let config = json::parse(
            r#"{"worktree_exceptions":["test.txt",{"folder":"/work/app","pattern":"notes.md"}]}"#,
        )
        .unwrap();
        let rail = Worktrees::new(CHECKOUTS.map(str::to_string).to_vec(), &config);
        let edited = |path: &str| rail.check(&edit(&[path]).get(), &[]);
        assert!(edited("test.txt").is_ok());
        rail.configure(&json::parse(r#"{"worktree_exceptions":["todo.md"]}"#).unwrap());
        assert!(edited("test.txt").is_err());
        assert!(edited("todo.md").is_ok());
        assert!(edited("notes.md").is_ok());
    }

    #[test]
    fn reading_the_main_checkout_is_never_blocked() {
        assert!(rail().check(&read(&["src/main.rs"]).get(), &[]).is_ok());
    }

    #[test]
    fn a_folder_that_is_no_checkout_is_edited_and_commanded_freely() {
        let rail = Worktrees::new(Vec::new(), &json::Value::Null);
        assert!(rail.check(&edit(&["notes.md"]).get(), &[]).is_ok());
        let command = attempt("bash", r#"{"command":"rm -rf build"}"#, &[]);
        assert!(rail.check(&command.get(), &[]).is_ok());
    }

    #[test]
    fn a_command_runs_in_a_worktree_and_not_in_the_main_checkout() {
        assert!(
            ran(
                "make test",
                Some(&sys::brand::fill("{folder}/worktrees/ABC-1"))
            )
            .is_ok()
        );
        assert!(
            ran(
                "make test",
                Some(&sys::brand::fill("services/pay/{folder}/worktrees/ABC-1"))
            )
            .is_ok()
        );
        let reason = ran("make test", None).unwrap_err();
        assert!(reason.contains("pass `folder`"));
        assert!(ran("sed -i s/a/b/ src/main.rs", Some("services/pay")).is_err());
        assert!(ran("ls", Some("/work")).is_err());
    }

    #[test]
    fn only_a_plain_harmless_git_command_runs_in_the_main_checkout() {
        for command in [
            &sys::brand::fill("git worktree add {folder}/worktrees/ABC-1 -b ABC-1 origin/develop"),
            "git fetch",
            "git status",
            "git log --oneline -5",
            "git submodule status",
            "git submodule update --init",
            "git submodule update --init --recursive pay-api",
            "git submodule update --init --remote",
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
            "git submodule foreach rm -rf .",
            "git submodule update --force",
            "git submodule update --checkout --merge",
            "git submodule deinit --all",
        ] {
            assert!(ran(command, None).is_err(), "{command}");
        }
    }
}
