use crate::card::Card;
use crate::lanes::{BUILD, placed};
use crate::store::{private_folder, write_whole};
use crate::value::{figure, object, string, text, whole};
use json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

mod placing;
mod serving;

pub(crate) use placing::{CHOSEN, picked, place_of};
pub(crate) use serving::ROUTES;

pub const CENTRAL: &str = "server";
pub const AUTO: &str = "auto";
const KEPT: &str = "workers.json";
const FOLDER: &str = "placed";
const MOST: usize = 8;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen {
    pub id: String,
    pub name: String,
    pub cores: u64,
    pub memory: u64,
    pub processor: u64,
    pub used: u64,
    pub lacks: String,
}

pub trait Workers: Send + Sync {
    fn online(&self) -> Vec<Seen>;

    fn dismiss(&self, id: &str);

    fn forget(&self, task: &str);
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Known {
    id: String,
    name: String,
    cores: u64,
    memory: u64,
    limit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub id: String,
    pub name: String,
    pub limit: Option<usize>,
    pub online: bool,
    pub lacks: String,
}

pub struct Crew {
    data: PathBuf,
    workers: OnceLock<Arc<dyn Workers>>,
    known: Mutex<Vec<Known>>,
}

fn usual(seen: &Seen) -> usize {
    usize::try_from(seen.cores / 3).map_or(1, |limit| limit.clamp(1, MOST))
}

fn read(value: &Value) -> Option<Known> {
    let number = |name| whole(value, name).and_then(|found| u64::try_from(found).ok());
    let id = text(value, "id");
    (!id.is_empty()).then(|| Known {
        id: id.to_string(),
        name: text(value, "name").to_string(),
        cores: number("cores").unwrap_or(0),
        memory: number("memory").unwrap_or(0),
        limit: number("limit").map_or(1, |limit| (limit as usize).clamp(1, MOST)),
    })
}

impl Known {
    fn value(&self) -> Value {
        object(vec![
            ("id", string(&self.id)),
            ("name", string(&self.name)),
            ("cores", figure(self.cores)),
            ("memory", figure(self.memory)),
            ("limit", figure(self.limit as u64)),
        ])
    }
}

impl Crew {
    pub fn open(data: &Path) -> Crew {
        let text = fs::read_to_string(data.join(KEPT)).unwrap_or_default();
        let kept = json::parse(&text).unwrap_or(Value::Null);
        let known = kept.as_array().unwrap_or_default().iter();
        Crew {
            data: data.to_path_buf(),
            workers: OnceLock::new(),
            known: Mutex::new(known.filter_map(read).collect()),
        }
    }

    pub fn led_by(&self, workers: Arc<dyn Workers>) {
        let _ = self.workers.set(workers);
    }

    fn known(&self) -> MutexGuard<'_, Vec<Known>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(&self, known: &[Known]) -> Result<(), String> {
        let all = Value::Array(known.iter().map(Known::value).collect());
        write_whole(&self.data.join(KEPT), &all.to_json())
    }

    pub(crate) fn alone(&self) -> bool {
        self.known().is_empty() && self.online().is_empty()
    }

    pub(crate) fn online(&self) -> Vec<Seen> {
        let online = self.workers.get().map(|workers| workers.online());
        let mut online = online.unwrap_or_default();
        online.sort_by(|one, two| (&one.name, &one.id).cmp(&(&two.name, &two.id)));
        let mut known = self.known();
        let mut next = known.clone();
        for seen in &online {
            match next.iter_mut().find(|each| each.id == seen.id) {
                Some(each) => {
                    each.name.clone_from(&seen.name);
                    (each.cores, each.memory) = (seen.cores, seen.memory);
                }
                None => next.push(Known {
                    id: seen.id.clone(),
                    name: seen.name.clone(),
                    cores: seen.cores,
                    memory: seen.memory,
                    limit: usual(seen),
                }),
            }
        }
        if next != *known {
            let _ = self.keep(&next);
            *known = next;
        }
        online
    }

    pub(crate) fn places(&self, central: Option<usize>) -> Vec<Place> {
        let online = self.online();
        let first = Place {
            id: CENTRAL.to_string(),
            name: String::new(),
            limit: central,
            online: true,
            lacks: String::new(),
        };
        let known = self.known().clone().into_iter().map(|each| {
            let seen = online.iter().find(|seen| seen.id == each.id);
            Place {
                online: seen.is_some(),
                lacks: seen.map_or_else(String::new, |seen| seen.lacks.clone()),
                limit: Some(each.limit),
                id: each.id,
                name: each.name,
            }
        });
        std::iter::once(first).chain(known).collect()
    }

    pub(crate) fn limited(&self, id: &str, limit: usize) -> Result<bool, String> {
        self.online();
        let mut known = self.known();
        let mut next = known.clone();
        let Some(each) = next.iter_mut().find(|each| each.id == id) else {
            return Ok(false);
        };
        each.limit = limit.clamp(1, MOST);
        self.keep(&next)?;
        *known = next;
        Ok(true)
    }

    pub(crate) fn dismiss(&self, id: &str) -> Result<Option<String>, String> {
        let mut known = self.known();
        let Some(at) = known.iter().position(|each| each.id == id) else {
            return Ok(None);
        };
        let mut next = known.clone();
        let gone = next.remove(at);
        self.keep(&next)?;
        *known = next;
        if let Some(workers) = self.workers.get() {
            workers.dismiss(id);
        }
        Ok(Some(gone.name))
    }

    pub(crate) fn forget(&self, task: &str) {
        let folder = self.data.join(FOLDER);
        for each in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = each.file_name().to_string_lossy().into_owned();
            if name == task || name.starts_with(&format!("{task}.")) {
                let _ = fs::remove_file(each.path()).or_else(|_| fs::remove_dir_all(each.path()));
            }
        }
        if let Some(workers) = self.workers.get() {
            workers.forget(task);
        }
    }

    pub(crate) fn write(&self, task: &str, place: &Place, away: bool) -> Result<(), String> {
        let file = self.data.join(FOLDER).join(task);
        if place.id == CENTRAL {
            let gone = fs::remove_file(&file);
            return match gone.is_ok() || !file.exists() {
                true => Ok(()),
                false => Err(format!("cannot move the task: {}", file.display())),
            };
        }
        private_folder(&self.data.join(FOLDER))?;
        let away = if away { "away\n" } else { "" };
        let name = place.name.replace('\n', " ");
        write_whole(&file, &format!("{}\n{name}\n{away}", place.id))
    }
}

pub(crate) fn busy(cards: &[Card], but: &str) -> HashMap<String, usize> {
    let mut busy = HashMap::new();
    let build = cards.iter().filter(|card| placed(card) == Some(BUILD));
    for card in build.filter(|card| card.id() != but) {
        *busy.entry(place_of(card)).or_default() += 1;
    }
    busy
}

#[cfg(test)]
mod tests;
