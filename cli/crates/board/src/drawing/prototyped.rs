use super::keeping::Kept;
use super::prompts::{MOVED, NOT_SHOWN};
use super::{ASKS, is, keep, runs, summed};
use crate::card::Card;
use crate::flow::Flow;
use crate::images::{self, named, shelf};
use crate::mapping::held;
use crate::store::{private_folder, write_whole};
use crate::value::{object, set, string, text};
use json::Value;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use toolbox::prototype::{CHANGES, PATCH, Shown, TOOL};
use toolbox::tasks::ANSWER;

const PICTURE: &str = ".png";

fn shot(root: &Path, name: &str) -> Result<Vec<u8>, String> {
    let bytes = images::checked(held(root, name)?)?;
    match images::kind(&bytes) {
        Some("png") => Ok(bytes),
        _ => Err(format!("{name} is not a PNG picture")),
    }
}

fn written(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut options = OpenOptions::new();
    let opened = options.write(true).create_new(true).mode(0o600).open(file);
    let written = opened.and_then(|mut opened| opened.write_all(bytes));
    written.map_err(|error| format!("cannot write {}: {error}", file.display()))
}

fn answered(folder: &Path, why: &str) -> std::io::Result<()> {
    let draft = folder.join(format!("{ANSWER}.new"));
    fs::write(&draft, why)?;
    fs::rename(&draft, folder.join(ANSWER))
}

fn waiting(item: &Value) -> bool {
    is(item) && text(item, "name") == TOOL && runs(item)
}

fn placed(card: &mut Card, (input, images): (Value, Value)) -> bool {
    card.items_with(|items| {
        let Some(item) = items.iter_mut().rfind(|item| waiting(item)) else {
            return false;
        };
        set(item, "input", input);
        set(item, "images", images);
        true
    })
}

impl Flow {
    pub(crate) fn prototyped(&self, id: &str, event: &Value) {
        let Some(card) = self
            .store
            .get(id)
            .filter(|card| !card.text("worktree").is_empty())
        else {
            return;
        };
        let folder = toolbox::tasks::shown(&self.data, Path::new(card.text("worktree")));
        let shown = event.get("shown").unwrap_or(&Value::Null);
        let told = match card.items().iter().any(waiting) {
            true => self.pictures((id, &folder), shown),
            false => Err(NOT_SHOWN.to_string()),
        };
        let told = told.and_then(|told| {
            let done = self.store.changed((id, false), |card| placed(card, told));
            done.filter(|done| *done)
                .map(drop)
                .ok_or_else(|| MOVED.to_string())
        });
        let _ = answered(&folder, told.err().as_deref().unwrap_or(""));
    }

    fn pictures(
        &self,
        (id, folder): (&str, &Path),
        given: &Value,
    ) -> Result<(Value, Value), String> {
        let mut shown = Shown::read(given)?;
        if shown.patch != CHANGES || !shown.shots.iter().all(|name| name.ends_with(PICTURE)) {
            return Err("it names other files".to_string());
        }
        let shots = shown.shots.iter().map(|name| shot(folder, name));
        let shots: Vec<Vec<u8>> = shots.collect::<Result<_, _>>()?;
        let patch = held(folder, CHANGES)?;
        if patch.len() as u64 > PATCH {
            return Err("its changes are over 1 MB".to_string());
        }
        let shelf = shelf(&self.data, id);
        private_folder(&shelf)?;
        shown.shots = images::keep((&self.data, id), self.random.as_ref(), &shots)?;
        shown.patch = format!("{}.diff", self.random.uuid());
        written(&shelf.join(&shown.patch), &patch)?;
        let name = format!("{}.json", self.random.uuid());
        let images = named(&shown.shots);
        let decisions = shown.decisions.iter();
        let decisions: Vec<super::Named> = decisions
            .map(|each| {
                let options = each.options.iter().map(|way| way.name.as_str());
                (each.name.as_str(), options.collect())
            })
            .collect();
        let mut input = summed(&name, (shown.width, shown.height), &decisions);
        let open = shown.decisions.iter().filter(|each| each.open());
        let asks = open.map(|each| string(&each.name)).collect();
        set(&mut input, ASKS, Value::Array(asks));
        let picks = shown.decisions.iter();
        let picks: Vec<Option<usize>> = picks.map(|each| (!each.open()).then_some(0)).collect();
        let mut item = object(vec![("input", input)]);
        keep(&mut item, &picks);
        let input = item.get("input").cloned().unwrap_or(Value::Null);
        write_whole(&shelf.join(&name), &Kept::Shown(shown).value().to_json())?;
        Ok((input, images))
    }

    pub(crate) fn unprototyped(&self, id: &str) {
        let Ok(card) = self.card(id) else {
            return;
        };
        let worktree = Path::new(card.text("worktree"));
        if worktree.as_os_str().is_empty() || card.is("planState", "pending") {
            return;
        }
        let copy = toolbox::tasks::prototype(worktree);
        if copy.parent().is_some_and(toolbox::worktree::plain) && toolbox::worktree::plain(&copy) {
            let made = fs::read_dir(toolbox::tasks::copies(&self.data, worktree));
            for each in made.into_iter().flatten().flatten() {
                let _ = fs::remove_dir_all(copy.join(each.file_name()));
            }
            let _ = fs::remove_dir(copy);
        }
        self.unkept(worktree);
    }

    pub(crate) fn unkept(&self, worktree: &Path) {
        if worktree.file_name().is_some() {
            let _ = fs::remove_dir_all(toolbox::tasks::prototypes(&self.data, worktree));
        }
    }
}
