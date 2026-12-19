use super::{fill, filled, folder, title};
use std::sync::OnceLock;

#[test]
fn the_folder_is_not_branded_and_the_title_is_the_name_capitalised() {
    assert_eq!(folder(), ".agents");
    assert_eq!(title().to_lowercase(), sys::brand::name());
}

#[test]
fn fills_a_text_from_the_name_and_the_folder_once() {
    assert_eq!(
        fill("{folder}/worktrees and {name}.task.id"),
        format!("{}/worktrees and {}.task.id", folder(), sys::brand::name())
    );
    static KEPT: OnceLock<String> = OnceLock::new();
    assert_eq!(filled(&KEPT, "{folder}"), folder());
    assert_eq!(filled(&KEPT, "ignored once filled"), folder());
}
