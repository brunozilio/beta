use super::{holding, repositories, reviewed};
use std::path::{Path, PathBuf};

fn held(path: &str) -> Option<PathBuf> {
    holding(Path::new("/h/.kept"), Path::new(path))
}

#[test]
fn a_task_folder_is_one_name_under_the_board_s_tasks_and_everything_below_it() {
    let task = Some(PathBuf::from("/h/.kept/board/tasks/a"));
    for path in ["", "/", "/api", "/api/src/lib.rs"] {
        assert_eq!(held(&format!("/h/.kept/board/tasks/a{path}")), task);
    }
}

#[test]
fn a_session_in_a_task_folder_or_below_it_looks_at_the_mark_of_that_task() {
    let look = |root: &str| reviewed(Path::new("/h/.kept"), Path::new(root));
    let mark = Some(PathBuf::from("/h/.kept/board/reviewed/a"));
    assert_eq!(look("/h/.kept/board/tasks/a"), mark);
    assert_eq!(look("/h/.kept/board/tasks/a/api"), mark);
    assert_eq!(look("/work/app"), None);
}

#[test]
fn nothing_else_in_the_home_is_a_task_folder() {
    for path in [
        "/h/.kept",
        "/h/.kept/board",
        "/h/.kept/board/tasks",
        "/h/.kept/board/tasks/",
        "/h/.kept/board/tasks/..",
        "/h/.kept/board/tasks/../people",
        "/h/.kept/board/tasks/a/../b",
        "/h/.kept/board/tasks-x/a",
        "/h/.kept/other/board/tasks/a",
        "/h/.kept/remote/a",
        "/h/.kept-other/board/tasks/a",
        "/work/board/tasks/a",
        "board/tasks/a",
    ] {
        assert_eq!(held(path), None, "{path}");
    }
}

#[test]
fn only_the_worktrees_right_under_a_task_folder_are_its_repositories() {
    let base = std::env::temp_dir().join(format!("task-trees-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let task = base.join("board/tasks/a");
    let admin = base.join("repos/api/.git/worktrees/api");
    for folder in [&task.join("api"), &task.join("notes"), &admin] {
        std::fs::create_dir_all(folder).unwrap();
    }
    let put = |path: PathBuf, text: String| std::fs::write(path, text).unwrap();
    put(base.join("repos/api/.git/HEAD"), "ref: x".to_string());
    put(admin.join("gitdir"), format!("{}/api/.git", task.display()));
    put(
        task.join("api/.git"),
        format!("gitdir: {}", admin.display()),
    );
    let tree = task.join("api").to_string_lossy().into_owned();
    assert_eq!(repositories(&base, &task), [tree]);
    assert!(repositories(&base, &task.join("api")).is_empty());
    assert!(repositories(&base.join("other"), &task).is_empty());
    std::fs::remove_dir_all(&base).unwrap();
}
