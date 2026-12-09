use crate::workspace::resolve;
use sdk::{Attempt, Guardrail, Past};

pub const FOLDER: &str = ".beta/worktrees";

pub struct Worktrees {
    pub checkouts: Vec<String>,
}

fn in_a_worktree(checkout: &str, path: &str) -> bool {
    let Some(rest) = path.strip_prefix(&format!("{checkout}/{FOLDER}/")) else {
        return false;
    };
    matches!(rest.split_once('/'), Some((name, file)) if !name.is_empty() && !file.is_empty())
}

impl Worktrees {
    fn main_checkout(&self, path: &str) -> Option<&str> {
        let mut checkouts = self.checkouts.iter().map(String::as_str);
        if checkouts.clone().any(|each| in_a_worktree(each, path)) {
            return None;
        }
        checkouts.find(|each| path.starts_with(&format!("{each}/")))
    }
}

impl Guardrail for Worktrees {
    fn name(&self) -> &'static str {
        "worktree"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if !attempt.edits {
            return Ok(());
        }
        for path in attempt.paths {
            let path = resolve(attempt.root, path);
            if let Some(checkout) = self.main_checkout(&path) {
                return Err(format!(
                    "{path} is in the main checkout of {checkout}, which is never edited; run `git worktree add {FOLDER}/<task id> -b <task id>` there and edit the copy inside {checkout}/{FOLDER}/<task id>"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Worktrees;
    use crate::testing::{attempt, edit};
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

    #[test]
    fn an_edit_in_the_main_checkout_is_blocked_and_says_how_to_open_a_worktree() {
        let reason = edited("src/main.rs").unwrap_err();
        assert!(reason.contains("git worktree add .beta/worktrees/<task id>"));
        assert!(edited("/work/app/README.md").is_err());
        assert!(edited("services/pay/src/lib.rs").is_err());
    }

    #[test]
    fn an_edit_inside_a_worktree_passes() {
        assert!(edited(".beta/worktrees/ABC-1/src/main.rs").is_ok());
        assert!(edited("/work/app/.beta/worktrees/ABC-1/README.md").is_ok());
        assert!(edited("services/pay/.beta/worktrees/ABC-1/src/lib.rs").is_ok());
    }

    #[test]
    fn the_worktrees_folder_itself_and_a_way_back_out_are_not_a_worktree() {
        assert!(edited(".beta/worktrees/notes.md").is_err());
        assert!(edited(".beta/worktrees/ABC-1/../../../src/main.rs").is_err());
    }

    #[test]
    fn reading_the_main_checkout_is_never_blocked() {
        let read = attempt("read_file", "{}", &["src/main.rs"]);
        assert!(rail().check(&read.get(), &[]).is_ok());
    }

    #[test]
    fn a_folder_that_is_no_checkout_is_edited_freely() {
        let rail = Worktrees {
            checkouts: Vec::new(),
        };
        assert!(rail.check(&edit(&["notes.md"]).get(), &[]).is_ok());
    }
}
