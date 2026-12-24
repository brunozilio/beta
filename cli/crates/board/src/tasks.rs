use crate::basing::{self, Theirs};
use crate::branches::branch_for;
use crate::card::Card;
use crate::git::{self, Repository};
use crate::machine::Programs;
use crate::rewind::{self, Rewound};
use crate::spent::spent;
use crate::store::private_folder;
use crate::syncing;
use crate::value::{cut, list, object, string, text};
use json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub fn trees_of(card: &Card) -> Vec<Value> {
    if matches!(card.0.get("trees"), Some(Value::Array(_))) {
        return list(&card.0, "trees").to_vec();
    }
    if card.text("worktree").is_empty() {
        return Vec::new();
    }
    let pull = card.0.get("pull").cloned().unwrap_or(Value::Null);
    vec![object(vec![
        ("name", string("")),
        ("repo", string(card.text("repo"))),
        ("path", string(card.text("worktree"))),
        ("branch", string(card.text("branch"))),
        ("base", string(card.text("base"))),
        ("pull", pull),
    ])]
}

pub fn path_of(tree: &Value) -> PathBuf {
    PathBuf::from(text(tree, "path"))
}

pub fn home_of(tree: &Value) -> PathBuf {
    PathBuf::from(text(tree, "repo"))
}

pub fn prefix_of(card: &Card, tree: &Value) -> String {
    let path = path_of(tree);
    let inside = path.strip_prefix(card.text("worktree"));
    inside.map_or_else(
        |_| String::new(),
        |inside| inside.to_string_lossy().into_owned(),
    )
}

fn joined(prefix: &str, path: &str) -> String {
    match prefix {
        "" => path.to_string(),
        prefix => format!("{prefix}/{path}"),
    }
}

pub fn open(
    programs: &Programs,
    card: &Card,
    (repos, data): (&[Repository], &Path),
) -> Result<Vec<(&'static str, Value)>, String> {
    let short = cut(card.id(), 6);
    let key = match (card.text("key"), card.text("account")) {
        ("", _) => format!("task-{short}"),
        (key, "") => key.to_string(),
        (key, _) => format!("{key}-{short}"),
    };
    let folder = data
        .join(toolbox::tasks::FOLDER)
        .join(branch_for(&key, "").0);
    private_folder(&folder)?;
    let mut trees = Vec::new();
    for repo in repos {
        let at = folder.join(&repo.name);
        let named = (key.as_str(), card.text("title"));
        let made = git::worktree(programs, Path::new(&repo.path), named, &at)?;
        trees.push(object(vec![
            ("name", string(&repo.name)),
            ("repo", string(&repo.path)),
            ("path", string(made.path)),
            ("branch", string(made.branch)),
            ("base", string(made.base)),
            ("pull", Value::Null),
        ]));
    }
    let first = |name: &str| string(trees.first().map_or("", |tree| text(tree, name)));
    Ok(vec![
        ("worktree", string(folder.to_string_lossy())),
        ("repo", first("repo")),
        ("branch", first("branch")),
        ("base", first("base")),
        ("trees", Value::Array(trees)),
    ])
}

pub fn changes(programs: &Programs, card: &Card) -> String {
    let each = |tree: &Value| {
        let shown = (text(tree, "base"), &*prefix_of(card, tree));
        git::changes(programs, &path_of(tree), shown)
    };
    trees_of(card).iter().map(each).collect()
}

pub fn all_changes(
    programs: &Programs,
    card: &Card,
    sent: impl Fn(&Value) -> Option<String>,
) -> Option<String> {
    let each = |tree: &Value| {
        let shown = (text(tree, "base"), &*prefix_of(card, tree));
        let path = path_of(tree);
        match sent(tree) {
            Some(head) => syncing::changes(programs, &path, shown, &head),
            None => {
                let (diff, whole) = git::read(programs, &path, shown);
                whole.then_some(diff)
            }
        }
    };
    trees_of(card).iter().map(each).collect()
}

pub fn files(programs: &Programs, card: &Card) -> Vec<String> {
    let trees = trees_of(card);
    let repo = card.text("repo");
    if trees.is_empty() {
        return match repo {
            "" => Vec::new(),
            repo => git::files(programs, Path::new(repo)),
        };
    }
    let each = |tree: &Value| {
        let prefix = prefix_of(card, tree);
        let listed = git::files(programs, &path_of(tree)).into_iter();
        listed
            .map(|path| joined(&prefix, &path))
            .collect::<Vec<_>>()
    };
    trees.iter().flat_map(each).collect()
}

pub fn snapshot(programs: &Programs, card: &Card) -> Result<String, String> {
    let mut taken = Vec::new();
    for tree in trees_of(card) {
        let path = path_of(&tree);
        let tree_at = rewind::snapshot(programs, &path)?;
        let base = basing::at(programs, &path, text(&tree, "base"));
        let kept = format!("{tree_at} {base}");
        taken.push((text(&tree, "path").to_string(), string(kept.trim())));
    }
    Ok(Value::Object(taken).to_json())
}

fn compared(programs: &Programs, tree: &Value, checkpoint: &str) -> (String, Theirs) {
    let (at, before) = checkpoint.split_once(' ').unwrap_or((checkpoint, ""));
    let given = (at, before, text(tree, "base"));
    let theirs = basing::theirs(programs, &path_of(tree), given);
    (at.to_string(), theirs)
}

fn checkpoints(card: &Card, checkpoint: &str) -> Vec<(Value, String)> {
    let trees = trees_of(card).into_iter();
    if !checkpoint.starts_with('{') {
        let first = trees.take(1);
        return first.map(|tree| (tree, checkpoint.to_string())).collect();
    }
    let taken = json::parse(checkpoint).unwrap_or(Value::Null);
    let at = |tree: Value| {
        let found = text(&taken, text(&tree, "path")).to_string();
        (!found.is_empty()).then_some((tree, found))
    };
    trees.filter_map(at).collect()
}

pub fn since(programs: &Programs, card: &Card, checkpoint: &str) -> Result<Vec<Rewound>, String> {
    let mut all = Vec::new();
    for (tree, at) in checkpoints(card, checkpoint) {
        let prefix = prefix_of(card, &tree);
        let (at, theirs) = compared(programs, &tree, &at);
        let mut found = rewind::since(programs, &path_of(&tree), &at)?;
        found.retain(|file| !theirs.moved.contains(&file.path));
        all.extend(found.into_iter().map(|file| Rewound {
            path: joined(&prefix, &file.path),
            ..file
        }));
    }
    Ok(all)
}

pub fn rewind(programs: &Programs, card: &Card, checkpoint: &str) -> Result<Vec<String>, String> {
    let mut kept = Vec::new();
    for (tree, at) in checkpoints(card, checkpoint) {
        let (at, theirs) = compared(programs, &tree, &at);
        let given = (&*at, &theirs.moved);
        let path = path_of(&tree);
        let changed = rewind::since(programs, &path, given.0)?;
        let shared = changed
            .iter()
            .filter(|file| theirs.shared.contains(&file.path));
        let prefix = prefix_of(card, &tree);
        kept.extend(shared.map(|file| joined(&prefix, &file.path)));
        rewind::rewind(programs, &path, given)?;
    }
    Ok(kept)
}

fn logs_of(folder: &Path) -> Option<PathBuf> {
    let tasks = folder.parent()?;
    let named = tasks.file_name()? == toolbox::tasks::FOLDER;
    let logs = tasks.parent()?.join(toolbox::tasks::LOGS);
    named.then_some(logs.join(folder.file_name()?))
}

pub fn drop_trees(programs: &Programs, card: &Card) {
    dropped(programs, card, |_| true);
}

pub fn drop_kept(programs: &Programs, card: &Card) {
    let kept = |tree: &Value| {
        let head = tree.get("pull").map_or("", |pull| text(pull, "head"));
        spent(programs, &path_of(tree), head)
    };
    dropped(programs, card, kept);
}

fn dropped(programs: &Programs, card: &Card, goes: impl Fn(&Value) -> bool) {
    let (gone, left): (Vec<Value>, Vec<Value>) = trees_of(card).into_iter().partition(goes);
    for tree in gone {
        let repo = PathBuf::from(text(&tree, "repo"));
        git::drop_worktree(programs, &repo, text(&tree, "path"));
    }
    let folder = card.text("worktree");
    let ours = matches!(card.0.get("trees"), Some(Value::Array(_)));
    if !ours || folder.is_empty() || !left.is_empty() {
        return;
    }
    let alone = list(&card.0, "trees").is_empty() && folder.contains("/tasks/");
    if let Some(logs) = logs_of(Path::new(folder)) {
        let _ = fs::remove_dir_all(logs);
    }
    let _ = match alone {
        true => fs::remove_dir_all(folder),
        false => fs::remove_dir(folder),
    };
}

#[cfg(test)]
mod tests;
