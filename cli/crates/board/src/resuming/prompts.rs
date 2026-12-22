use crate::card::Card;
use crate::git;
use crate::machine::Programs;
use crate::syncing;
use crate::tasks::{path_of, trees_of};
use crate::trouble::{conflicting, failed_checks, failing, target};
use crate::value::{said, text};
use json::Value;

fn told(pull: &Value, base: &str) -> String {
    let mut parts = vec![format!(
        "pull request #{} {} is {}",
        said(pull.get("number")),
        text(pull, "url"),
        text(pull, "state").to_lowercase()
    )];
    if conflicting(pull) {
        parts.push(format!("it conflicts with {base}"));
    }
    if failing(pull) {
        let failed = failed_checks(pull);
        let named = failed
            .iter()
            .map(|each| format!("{} {}", text(each, "name"), text(each, "link")));
        let named: Vec<String> = named.map(|each| each.trim().to_string()).collect();
        parts.push(format!("its checks fail: {}", named.join(", ")));
    }
    parts.join("; ")
}

pub fn standing(programs: &Programs, card: &Card) -> String {
    let each = |tree: &Value| {
        let path = path_of(tree);
        let commits = syncing::commits(programs, &path, text(tree, "base"));
        let mut lines = vec![format!(
            "- {} on the branch {}, from {}:",
            path.display(),
            text(tree, "branch"),
            text(tree, "base")
        )];
        match commits.is_empty() {
            true => lines.push("  - nothing committed yet".to_string()),
            false => lines.extend(commits.iter().map(|commit| format!("  - commit {commit}"))),
        }
        if git::dirty(programs, &path) {
            lines.push("  - changes not committed yet".to_string());
        }
        let pull = tree.get("pull").filter(|pull| **pull != Value::Null);
        lines.extend(pull.map(|pull| format!("  - {}", told(pull, target(tree)))));
        lines.join("\n")
    };
    let trees = trees_of(card);
    trees.iter().map(each).collect::<Vec<_>>().join("\n")
}
