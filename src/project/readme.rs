use crate::hooks::guardrails::{keep_out_of_git, worktrees};
use sdk::ports::Files;

const README: &str = "# Worktrees of {name} sessions

Each folder here is a git worktree that a {name} session works in, named after the session's task. Do not edit, move or delete one: talk to the session that works in it.

- `{name} mail list` shows the sessions with their state, task and workspace.
- `{name} mail send --worktree {folder}/worktrees/<task> --from <your name> \"<message>\"` leaves a letter for that session's agent, from the repository's root, even when the session is closed.
- `{name} mail read --as <your name> --follow` prints its answers as they arrive.

`{name} mail --help` explains the rest.
";

pub fn explain_worktrees(files: &dyn Files, root: &str) {
    let root = root.trim_end_matches('/');
    let folder = format!("{root}/{}", worktrees());
    let readme = format!("{folder}/README.md");
    let used = files.list(&folder).is_ok_and(|entries| !entries.is_empty());
    if used && !files.exists(&readme) {
        keep_out_of_git(files, root);
        let _ = files.write(&readme, &sys::brand::fill(README));
    }
}

#[cfg(test)]
mod tests {
    use super::explain_worktrees;
    use sdk::ports::Files;
    use testkit::Memory;

    #[test]
    fn a_worktrees_folder_gets_a_readme_once_and_stays_out_of_git() {
        let files = Memory::default();
        let at = |path: &str| sys::brand::fill(&format!("/repo/{{folder}}/{path}"));
        explain_worktrees(&files, "/repo");
        assert!(!files.exists(&at("worktrees/README.md")));
        files.write(&at("worktrees/SIS-1/a.txt"), "x").unwrap();
        explain_worktrees(&files, "/repo/");
        let readme = files.read(&at("worktrees/README.md")).unwrap();
        assert!(readme.contains(&sys::brand::fill("`{name} mail --help`")));
        assert!(!readme.contains("{name}") && !readme.contains("{folder}"));
        assert!(files.exists(&at(".gitignore")));
        files.write(&at("worktrees/README.md"), "kept").unwrap();
        explain_worktrees(&files, "/repo");
        assert_eq!(files.read(&at("worktrees/README.md")).unwrap(), "kept");
    }
}
