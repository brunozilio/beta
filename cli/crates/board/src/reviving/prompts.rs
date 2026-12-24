use super::{former, merged};
use crate::card::Card;
use crate::tasks::{path_of, trees_of};
use crate::value::text;
use json::Value;

pub fn news(card: &Card) -> String {
    let fresh = |tree: &Value| {
        let before = match merged(former(tree)?) {
            true => "what was done there before is already merged",
            false => "its folder was made again",
        };
        let (path, branch) = (path_of(tree), text(tree, "branch"));
        let base = text(tree, "base");
        Some(format!(
            "- {}: {before}, and it is now on the new branch {branch}, made from {base}",
            path.display()
        ))
    };
    let fresh: Vec<String> = trees_of(card).iter().filter_map(fresh).collect();
    format!(
        "This task was delivered before, so the work goes on from the updated base:\n{}\nDo not do the merged work again and do not go back to the old branch. Commit what you change now in Conventional Commits; do not push and do not open a pull request: the board opens a new one after the review.",
        fresh.join("\n")
    )
}

pub fn merging(base: &str) -> String {
    format!("chore: merge {base}")
}
