use super::keeping::{Kept, of};
use super::{complete, latest};
use crate::apart::Apart;
use crate::card::Card;
use crate::flow::Flow;
use crate::git::git;
use crate::images::shelf;
use crate::machine::Programs;
use crate::prompts::{prototyped, unclean};
use crate::resuming::building;
use crate::tasks::{self, path_of, trees_of};
use crate::value::{figure, holds, object, set, string, text, whole, within};
use json::Value;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use toolbox::prototype::Shown;

const GRAFT: &str = "graft";
const PATCH: &str = "patch";
const SWITCH: &str = "switch";
const REFUSED: &str = "refused";
const TOLD: &str = "told";
const LEFT: &str = "left";
const FOLDER: &str = ".agents";
const GIVEN: &str = "prototype.diff";
const RETURNS: i64 = 2;
const NAMED: usize = 5;

fn graft(card: &Card) -> Option<&Value> {
    card.0.get(GRAFT).filter(|graft| **graft != Value::Null)
}

pub fn untold(card: &Card) -> bool {
    graft(card).is_some_and(|graft| !holds(graft.get(TOLD)))
}

pub fn ungrafted(card: &mut Card) {
    if graft(card).is_some() && !building(card) {
        card.set(GRAFT, Value::Null);
    }
}

fn noted(card: &mut Card, name: &str, value: Value) {
    if let Some(graft) = within(&mut card.0, GRAFT).filter(|graft| **graft != Value::Null) {
        set(graft, name, value);
    }
}

pub(super) fn grafted(card: &Card, (picks, switch): (&str, &str)) -> (String, Vec<String>) {
    let refused = graft(card).is_some_and(|graft| holds(graft.get(REFUSED)));
    let shot = super::picture(card).into_iter().collect();
    (prototyped(picks, (switch, refused)), shot)
}

fn applied(programs: &Programs, tree: &Path, patch: &Path) -> bool {
    let Ok(apart) = Apart::open(programs, tree) else {
        return false;
    };
    let patch = patch.to_string_lossy();
    git(
        &apart.programs,
        tree,
        &["apply", "--whitespace=nowarn", &patch],
    )
    .is_ok()
}

fn given(root: &Path, patch: &Path) -> io::Result<()> {
    let folder = root.join(FOLDER);
    let _ = fs::create_dir(&folder);
    if !toolbox::worktree::plain(&folder) {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    let bytes = fs::read(patch)?;
    let file = folder.join(GIVEN);
    let _ = fs::remove_file(&file);
    let mut options = OpenOptions::new();
    let options = options.write(true).create_new(true).mode(0o600);
    options.open(&file)?.write_all(&bytes)
}

pub(super) fn left(diff: &str, switch: &str) -> Vec<String> {
    let (mut file, mut found) = ("", Vec::new());
    for line in diff.lines() {
        let head = line.strip_prefix("diff --git ");
        if let Some(head) = head {
            file = head.rsplit_once(" b/").map_or(head, |(_, path)| path);
        }
        let own = (head.is_some() || line.starts_with('+')) && line.contains(switch);
        if own && found.last().is_none_or(|last| last != file) {
            found.push(file.to_string());
        }
    }
    found
}

fn listed(files: &[String]) -> String {
    let shown: Vec<&str> = files.iter().take(NAMED).map(String::as_str).collect();
    match files.len().saturating_sub(NAMED) {
        0 => shown.join(", "),
        more => format!("{} (+{more})", shown.join(", ")),
    }
}

impl Flow {
    fn prototype(&self, card: &Card) -> Option<Shown> {
        let item = latest(card).filter(|item| complete(item))?;
        match of(&self.data, card, item)? {
            Kept::Shown(shown) => Some(shown),
            Kept::Drawn(_) => None,
        }
    }

    fn ungrown(&self, card: &Card) -> Option<Shown> {
        let done = graft(card).map_or("", |graft| text(graft, PATCH));
        self.prototype(card).filter(|shown| shown.patch != done)
    }

    pub(crate) fn starts_over(&self, card: &Card) -> bool {
        self.ungrown(card).is_some()
    }

    pub(crate) fn grafts(&self, id: &str) {
        let Some(card) = self.store.get(id).filter(building) else {
            return;
        };
        let Some(shown) = self.ungrown(&card) else {
            return;
        };
        let patch: PathBuf = shelf(&self.data, id).join(&shown.patch);
        let trees = trees_of(&card);
        let named = |path: &PathBuf| path.file_name().is_some_and(|n| *n == *shown.repository);
        let tree = trees.iter().map(path_of).find(named);
        let done = tree.is_some_and(|tree| applied(&self.programs, &tree, &patch));
        if !done {
            let _ = given(Path::new(card.text("worktree")), &patch);
        }
        self.store.edit(id, |card| {
            let fields = vec![
                (PATCH, string(&shown.patch)),
                (SWITCH, string(&shown.switch)),
                (REFUSED, Value::Bool(!done)),
                (TOLD, Value::Bool(false)),
                (LEFT, figure(0)),
            ];
            card.set(GRAFT, object(fields));
        });
    }

    pub(crate) fn grafts_told(&self, id: &str) {
        self.store
            .edit(id, |card| noted(card, TOLD, Value::Bool(true)));
    }

    pub(crate) fn uncleaned(&self, card: &Card) -> bool {
        let Some(graft) = graft(card).filter(|_| building(card)) else {
            return false;
        };
        let (id, switch) = (card.id(), text(graft, SWITCH));
        let files = left(&tasks::changes(&self.programs, card), switch);
        let times = whole(graft, LEFT).unwrap_or(0);
        let next = match files.is_empty() {
            true => 0,
            false => (times + 1).min(RETURNS),
        };
        if next != times {
            let next = figure(next as u64);
            self.store.edit(id, |card| noted(card, LEFT, next));
        }
        if files.is_empty() {
            return false;
        }
        let names = listed(&files);
        match times < RETURNS {
            true => {
                let words = unclean(switch, &names);
                self.speak(id, (&words, Vec::new()), (card.text("effort"), None), 0);
            }
            false => self.fail(
                id,
                &format!("The prototype is still in the changes: {names}"),
            ),
        }
        true
    }
}

#[cfg(test)]
mod tests;
