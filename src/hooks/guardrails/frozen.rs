use super::workspace::resolve;
use super::writes::writes;
use json::Value;
use sdk::ports::Files;
use sdk::{Attempt, Guardrail, Past};

const WORKTREES: &str = "/.beta/worktrees/";
const CHANGES: &str = "specs/changes";
const LIST: &str = ".frozen";

pub struct Frozen;

struct Lock {
    root: String,
    list: String,
    paths: Vec<String>,
}

impl Lock {
    fn read(files: &dyn Files, root: &str, list: String) -> Option<Lock> {
        let text = files.read(&list).ok()?;
        let paths = text
            .lines()
            .map(|line| line.trim().trim_start_matches("./").to_string())
            .filter(|line| !line.is_empty())
            .collect();
        Some(Lock {
            root: root.to_string(),
            list,
            paths,
        })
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

fn locks(files: &dyn Files, path: &str, root: &str) -> Vec<Lock> {
    if let Some(at) = path.find(WORKTREES) {
        let after = &path[at + WORKTREES.len()..];
        let id = after.split('/').next().unwrap_or(after);
        let worktree = &path[..at + WORKTREES.len() + id.len()];
        let list = format!("{worktree}/{CHANGES}/{id}{LIST}");
        return Lock::read(files, worktree, list).into_iter().collect();
    }
    let folder = format!("{root}/{CHANGES}");
    let listed = files.list(&folder).unwrap_or_default();
    listed
        .into_iter()
        .filter(|entry| !entry.folder && entry.path.ends_with(LIST))
        .filter_map(|entry| {
            let list = resolve(&folder, &entry.path);
            Lock::read(files, root, list)
        })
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
            let folder = attempt
                .paths
                .first()
                .map_or(root.clone(), |path| resolve(&root, path));
            let named = locks(attempt.files, &folder, &root)
                .into_iter()
                .find(|lock| writes(command) && lock.named_in(command));
            return match named {
                Some(lock) => Err(refused(&lock.list)),
                None => Ok(()),
            };
        }
        for path in attempt.paths.iter().map(|path| resolve(&root, path)) {
            if locks(attempt.files, &path, &root)
                .iter()
                .any(|lock| lock.holds(&path))
            {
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

    const TREE: &str = "/work/app/.beta/worktrees/ABC-1";

    fn list() -> (String, String) {
        (
            format!("{TREE}/specs/changes/ABC-1.frozen"),
            "src/test/OrderIT.java\ncypress/e2e/orders/\n".to_string(),
        )
    }

    #[test]
    fn frozen_tests_and_their_list_cannot_be_edited_but_the_code_can() {
        let (path, text) = list();
        let frozen = |file: &str| edit(&[&format!("{TREE}/{file}")]).with_file(&path, &text);
        let test = Frozen
            .check(&frozen("src/test/OrderIT.java").get(), &[])
            .unwrap_err();
        assert!(test.contains("only a person changes a frozen test"));
        assert!(
            Frozen
                .check(&frozen("cypress/e2e/orders/new.cy.ts").get(), &[])
                .is_err()
        );
        assert!(
            Frozen
                .check(&frozen("specs/changes/ABC-1.frozen").get(), &[])
                .is_err()
        );
        assert!(
            Frozen
                .check(&frozen("src/main/Order.java").get(), &[])
                .is_ok()
        );
        let looked = read(&[&format!("{TREE}/src/test/OrderIT.java")]).with_file(&path, &text);
        assert!(Frozen.check(&looked.get(), &[]).is_ok());
    }

    #[test]
    fn before_the_list_exists_the_tests_are_free_to_write() {
        let free = edit(&[&format!("{TREE}/src/test/OrderIT.java")]);
        assert!(Frozen.check(&free.get(), &[]).is_ok());
        let first = edit(&[&format!("{TREE}/specs/changes/ABC-1.frozen")]);
        assert!(Frozen.check(&first.get(), &[]).is_ok());
    }

    #[test]
    fn a_command_that_would_change_a_frozen_test_is_refused_and_one_that_reads_it_runs() {
        let (path, text) = list();
        let folder = format!(r#""folder":"{TREE}""#);
        let run = |command: &str| {
            attempt(
                "bash",
                &format!(r#"{{"command":"{command}",{folder}}}"#),
                &[TREE],
            )
            .with_file(&path, &text)
        };
        assert!(
            Frozen
                .check(&run("sed -i s/1/2/ src/test/OrderIT.java").get(), &[])
                .is_err()
        );
        assert!(
            Frozen
                .check(&run("rm specs/changes/ABC-1.frozen").get(), &[])
                .is_err()
        );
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
    fn a_session_opened_in_the_worktree_reads_the_lists_at_its_root() {
        let path = "/work/app/specs/changes/ABC-1.frozen";
        let held = edit(&["src/test/OrderIT.java"]).with_file(path, "src/test/OrderIT.java\n");
        assert!(Frozen.check(&held.get(), &[]).is_err());
    }
}
