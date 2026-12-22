use super::holding;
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
