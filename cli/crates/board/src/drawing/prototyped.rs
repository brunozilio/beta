use super::keeping::Kept;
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
        let Ok(card) = self.card(id) else {
            return;
        };
        let worktree = card.text("worktree").to_string();
        if worktree.is_empty() || !card.items().iter().any(waiting) {
            return;
        }
        let folder = toolbox::tasks::shown(Path::new(&worktree));
        let told = self.pictures((id, &folder), event.get("shown").unwrap_or(&Value::Null));
        let _ = fs::remove_dir_all(&folder);
        match told {
            Ok(told) => {
                self.store.changed((id, false), |card| {
                    placed(card, told);
                });
            }
            Err(why) => self.note(
                id,
                &format!("The pictures of the prototype were left out: {why}"),
            ),
        }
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
        let worktree = card.text("worktree");
        if worktree.is_empty() || card.is("planState", "pending") {
            return;
        }
        let _ = fs::remove_dir_all(toolbox::tasks::prototype(Path::new(worktree)));
    }
}
