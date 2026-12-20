use super::drafted;
use crate::card::Card;
use crate::testing::Scratch;
use json::Value;

fn task(scratch: &Scratch) -> Card {
    let worktree = Value::String(scratch.0.join("task").to_string_lossy().into_owned());
    Card::blank("c", vec![("worktree", worktree)])
}

#[test]
fn a_plan_is_read_from_the_task_s_plans_folder_and_nowhere_else() {
    let scratch = Scratch::new("drafted");
    scratch.write("task/.agents/plans/free.md", "the plan");
    scratch.write("config.json", "secret");
    let card = task(&scratch);
    assert_eq!(drafted(&card, Some(".agents/plans/free.md")), "the plan");
    let outside = scratch.0.join("config.json").to_string_lossy().into_owned();
    for path in [
        ".agents/plans/../../config.json",
        outside.as_str(),
        &format!("{}/.agents/plans/../config.json", scratch.text()),
    ] {
        assert_eq!(drafted(&card, Some(path)), "", "{path}");
    }
}

#[cfg(unix)]
#[test]
fn a_link_in_the_plans_folder_that_leaves_it_is_not_followed() {
    let scratch = Scratch::new("linked");
    scratch.write("task/.agents/plans/free.md", "the plan");
    scratch.write("config.json", "secret");
    let link = scratch.0.join("task/.agents/plans/away.md");
    std::os::unix::fs::symlink(scratch.0.join("config.json"), link).unwrap();
    assert_eq!(drafted(&task(&scratch), Some(".agents/plans/away.md")), "");
}
