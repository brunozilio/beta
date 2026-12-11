use super::workspace::resolve;
use super::worktrees::worktrees;
use super::writes::writes;
use json::Value;
use sdk::ports::Files;
use sdk::{Attempt, Guardrail, Past};

const LIST: &str = ".frozen";

pub struct Frozen;

struct Lock {
    root: String,
    list: String,
    paths: Vec<String>,
}

impl Lock {
    fn of(files: &dyn Files, path: &str) -> Option<Lock> {
        let marker = format!("/{}/", worktrees());
        let start = path.find(&marker)? + marker.len();
        let after = &path[start..];
        let name = after.split('/').next().unwrap_or(after);
        let id = name.strip_suffix(LIST).unwrap_or(name);
        let root = format!("{}{id}", &path[..start]);
        let list = format!("{root}{LIST}");
        let text = files.read(&list).ok()?;
        let paths = text
            .lines()
            .map(|line| line.trim().trim_start_matches("./").to_string())
            .filter(|line| !line.is_empty())
            .collect();
        Some(Lock { root, list, paths })
    }

    fn holds(&self, path: &str) -> bool {
        path == self.list
            || self.paths.iter().any(|held| {
                let full = format!("{}/{held}", self.root);
                path == full || (held.ends_with('/') && path.starts_with(&full))
            })
    }

    fn named_in(&self, command: &str) -> bool {
        let list = self.list.rsplit('/').next().unwrap_or(&self.list);
        command.contains(list)
            || self
                .paths
                .iter()
                .any(|held| command.contains(held.as_str()))
    }
}

fn mentioned(files: &dyn Files, command: &str, folder: &str) -> Vec<Lock> {
    let marker = format!("{}/", worktrees());
    let named = command
        .split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '=' | ';' | '&' | '|'))
        .filter(|word| word.contains(&marker))
        .map(|word| resolve(folder, word));
    std::iter::once(folder.to_string())
        .chain(named)
        .filter_map(|path| Lock::of(files, &path))
        .collect()
}

fn refused(path: &str) -> String {
    format!(
        "{path} is frozen: an acceptance test the QA approved, or the list that freezes them. The change must pass the test as it is. When the test and the spec contradict each other, stop and tell the person which criterion and which test; only a person changes a frozen test."
    )
}

impl Guardrail for Frozen {
    fn name(&self) -> &'static str {
        "frozen"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if attempt.read_only {
            return Ok(());
        }
        let root = resolve(attempt.root, "");
        if let Some(command) = attempt.args.get("command").and_then(Value::as_str) {
            if !writes(command) {
                return Ok(());
            }
            let folder = attempt
                .paths
                .first()
                .map_or(root.clone(), |path| resolve(&root, path));
            return match mentioned(attempt.files, command, &folder)
                .into_iter()
                .find(|lock| lock.named_in(command))
            {
                Some(lock) => Err(refused(&lock.list)),
                None => Ok(()),
            };
        }
        for path in attempt.paths.iter().map(|path| resolve(&root, path)) {
            if Lock::of(attempt.files, &path).is_some_and(|lock| lock.holds(&path)) {
                return Err(refused(&path));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Frozen;
    use crate::hooks::guardrails::testing::{attempt, edit, read};
    use sdk::Guardrail;

    fn tree() -> String {
        sys::brand::fill("/work/app/{folder}/worktrees/ABC-1")
    }

    fn list() -> (String, String) {
        let tree = tree();
        (
            format!("{tree}.frozen"),
            "src/test/OrderIT.java\ncypress/e2e/orders/\n".to_string(),
        )
    }

    #[test]
    fn frozen_tests_and_their_list_cannot_be_edited_but_the_code_can() {
        let tree = tree();
        let (path, text) = list();
        let frozen = |file: &str| edit(&[&format!("{tree}/{file}")]).with_file(&path, &text);
        let test = Frozen
            .check(&frozen("src/test/OrderIT.java").get(), &[])
            .unwrap_err();
        assert!(test.contains("only a person changes a frozen test"));
        assert!(
            Frozen
                .check(&frozen("cypress/e2e/orders/new.cy.ts").get(), &[])
                .is_err()
        );
        let list = edit(&[&path]).with_file(&path, &text);
        assert!(Frozen.check(&list.get(), &[]).is_err());
        assert!(
            Frozen
                .check(&frozen("src/main/Order.java").get(), &[])
                .is_ok()
        );
        let looked = read(&[&format!("{tree}/src/test/OrderIT.java")]).with_file(&path, &text);
        assert!(Frozen.check(&looked.get(), &[]).is_ok());
    }

    #[test]
    fn before_the_list_exists_the_tests_are_free_to_write() {
        let tree = tree();
        let free = edit(&[&format!("{tree}/src/test/OrderIT.java")]);
        assert!(Frozen.check(&free.get(), &[]).is_ok());
        let first = edit(&[&format!("{tree}.frozen")]);
        assert!(Frozen.check(&first.get(), &[]).is_ok());
    }

    #[test]
    fn a_command_that_would_change_a_frozen_test_is_refused_and_one_that_reads_it_runs() {
        let tree = tree();
        let (path, text) = list();
        let folder = format!(r#""folder":"{tree}""#);
        let run = |command: &str| {
            attempt(
                "bash",
                &format!(r#"{{"command":"{command}",{folder}}}"#),
                &[tree.as_str()],
            )
            .with_file(&path, &text)
        };
        assert!(
            Frozen
                .check(&run("sed -i s/1/2/ src/test/OrderIT.java").get(), &[])
                .is_err()
        );
        assert!(Frozen.check(&run("rm ../ABC-1.frozen").get(), &[]).is_err());
        assert!(
            Frozen
                .check(&run("cat src/test/OrderIT.java").get(), &[])
                .is_ok()
        );
        assert!(
            Frozen
                .check(&run("sed -i s/1/2/ src/main/Order.java").get(), &[])
                .is_ok()
        );
    }

    #[test]
    fn a_command_run_above_the_worktree_is_held_by_the_paths_it_names() {
        let (path, text) = list();
        let run = |command: &str| {
            attempt(
                "bash",
                &format!(r#"{{"command":"{command}","folder":"/work"}}"#),
                &["/work"],
            )
            .with_file(&path, &text)
        };
        let tree = &sys::brand::fill("app/{folder}/worktrees/ABC-1");
        assert!(
            Frozen
                .check(
                    &run(&format!("sed -i s/1/2/ {tree}/src/test/OrderIT.java")).get(),
                    &[]
                )
                .is_err()
        );
        assert!(
            Frozen
                .check(&run(&format!("rm {tree}.frozen")).get(), &[])
                .is_err()
        );
        assert!(
            Frozen
                .check(
                    &run(&format!("sed -i s/1/2/ {tree}/src/main/Order.java")).get(),
                    &[]
                )
                .is_ok()
        );
    }
}
