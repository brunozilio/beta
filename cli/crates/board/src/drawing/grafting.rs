use super::keeping::{Kept, of};
use super::prompts::{Code, prototyped, unclean};
use super::{complete, latest};
use crate::apart::Apart;
use crate::card::Card;
use crate::flow::Flow;
use crate::git::git;
use crate::images::shelf;
use crate::machine::Programs;
use crate::resuming::building;
use crate::tasks::{self, path_of, trees_of};
use crate::value::{figure, holds, object, set, string, text, whole, within};
use json::Value;
use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use toolbox::prototype::Shown;

const GRAFT: &str = "graft";
const PATCH: &str = "patch";
const SWITCH: &str = "switch";
const REFUSED: &str = "refused";
const APPLYING: &str = "applying";
const UNGIVEN: &str = "ungiven";
const TOLD: &str = "told";
const LEFT: &str = "left";
const FOLDER: &str = ".agents";
const GIVEN: &str = "prototype.diff";
const RETURNS: i64 = 2;
const NAMED: usize = 5;
const UNREAD: &str = "The changes could not be searched for what is left of the prototype; send a message to try again";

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
    let says = |name| graft(card).is_some_and(|graft| holds(graft.get(name)));
    let code = match (says(REFUSED), says(UNGIVEN)) {
        (false, _) => Code::There,
        (true, false) => Code::Given,
        (true, true) => Code::Lost,
    };
    let shot = super::picture(card).into_iter().collect();
    (prototyped(picks, (switch, code)), shot)
}

fn applied(programs: &Programs, tree: &Path, (patch, again): (&Path, bool)) -> bool {
    let Ok(apart) = Apart::open(programs, tree) else {
        return false;
    };
    let patch = patch.to_string_lossy();
    let ran = |words: &[&str]| git(&apart.programs, tree, words).is_ok();
    let there = || ran(&["apply", "--reverse", "--check", &patch]);
    (again && there()) || ran(&["apply", "--whitespace=nowarn", &patch]) || there()
}

fn aside(file: &Path) -> io::Result<()> {
    let there = |file: &Path| fs::symlink_metadata(file).is_ok();
    if !there(file) || file.is_dir() {
        return Ok(());
    }
    let named = |at: usize| file.with_file_name(format!("prototype.{at}.diff"));
    let free = (1..).map(named).find(|file| !there(file));
    free.map_or(Ok(()), |free| fs::rename(file, free))
}

fn given(root: &Path, patch: &Path) -> io::Result<()> {
    let folder = root.join(FOLDER);
    let _ = fs::create_dir(&folder);
    if !toolbox::worktree::plain(&folder) {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    let bytes = fs::read(patch)?;
    let file = folder.join(GIVEN);
    aside(&file)?;
    let mut options = OpenOptions::new();
    let options = options.write(true).create_new(true).mode(0o600);
    options.open(&file)?.write_all(&bytes)
}

fn left(programs: &Programs, tree: &Path, switch: &str) -> Result<Vec<String>, String> {
    let apart = Apart::open(programs, tree)?;
    let listed = [
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ];
    let names = git(&apart.programs, tree, &listed)?;
    let search = ["git", "grep", "--untracked", "-l", "-z", "-F", "-e", switch];
    let held = apart.programs.run(&search, tree);
    if !held.ok && !held.err.trim().is_empty() {
        return Err(held.err.trim().to_string());
    }
    let there = |name: &&str| fs::symlink_metadata(tree.join(name)).is_ok();
    let named = names.split('\0').filter(|name| name.contains(switch));
    let all = held.out.split('\0').chain(named.filter(there));
    let all: BTreeSet<&str> = all.filter(|name| !name.is_empty()).collect();
    Ok(all.into_iter().map(str::to_string).collect())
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
        let done = graft(card).filter(|graft| !holds(graft.get(APPLYING)));
        let done = done.map_or("", |graft| text(graft, PATCH));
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
        let again = graft(&card).is_some_and(|graft| text(graft, PATCH) == shown.patch);
        let patch: PathBuf = shelf(&self.data, id).join(&shown.patch);
        let fields = vec![
            (PATCH, string(&shown.patch)),
            (SWITCH, string(&shown.switch)),
            (APPLYING, Value::Bool(true)),
            (TOLD, Value::Bool(false)),
            (LEFT, figure(0)),
        ];
        self.store
            .change(id, |card| card.set(GRAFT, object(fields)));
        let trees = trees_of(&card);
        let named = |path: &PathBuf| path.file_name().is_some_and(|n| *n == *shown.repository);
        let tree = trees.iter().map(path_of).find(named);
        let done = tree.is_some_and(|tree| applied(&self.programs, &tree, (&patch, again)));
        let left = done.then_some(Ok(()));
        let left = left.unwrap_or_else(|| given(Path::new(card.text("worktree")), &patch));
        if let Err(why) = &left {
            self.note(
                id,
                &format!("The prototype's code was not left to read: {why}"),
            );
        }
        self.store.change(id, |card| {
            noted(card, REFUSED, Value::Bool(!done));
            noted(card, UNGIVEN, Value::Bool(left.is_err()));
            noted(card, APPLYING, Value::Bool(false));
        });
    }

    pub(crate) fn grafts_told(&self, id: &str) {
        self.store
            .edit(id, |card| noted(card, TOLD, Value::Bool(true)));
    }

    fn leftovers(&self, card: &Card, switch: &str) -> Result<Vec<String>, String> {
        let mut all = Vec::new();
        for tree in trees_of(card) {
            let prefix = tasks::prefix_of(card, &tree);
            let found = left(&self.programs, &path_of(&tree), switch)?;
            all.extend(found.into_iter().map(|name| match prefix.as_str() {
                "" => name,
                prefix => format!("{prefix}/{name}"),
            }));
        }
        Ok(all)
    }

    pub(crate) fn uncleaned(&self, card: &Card) -> bool {
        let Some(graft) = graft(card).filter(|_| building(card)) else {
            return false;
        };
        let (id, switch) = (card.id(), text(graft, SWITCH));
        let Ok(files) = self.leftovers(card, switch) else {
            self.fail(id, UNREAD);
            return true;
        };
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
