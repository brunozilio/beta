use super::made;
use crate::card::Card;
use crate::flow::Flow;
use crate::machine::now;
use crate::runner::Ended;
use crate::showing::marked_note;
use crate::store::private_folder;
use crate::value::{cut, figure, list, object, string, text, whole};
use json::Value;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use toolbox::pieces::{CAPTION, FILES, FOLDER, LONGEST, NAME, ending, fits, most};

const KEPT: &str = "pieces";
const ROUNDS: usize = 12;
const WHOLE: usize = 60 * 1024 * 1024;

struct Taken {
    bytes: Vec<u8>,
    ending: &'static str,
    name: String,
    seconds: u64,
}

pub fn rounds(card: &Card) -> &[Value] {
    list(&card.0, KEPT)
}

pub fn folder(data: &Path, id: &str) -> PathBuf {
    data.join(KEPT).join(id)
}

pub fn forget(data: &Path, id: &str) {
    let _ = fs::remove_dir_all(folder(data, id));
}

pub fn names(rounds: &[Value]) -> Vec<String> {
    let files = rounds.iter().flat_map(|round| list(round, "files"));
    files.map(|file| text(file, "file").to_string()).collect()
}

fn plain(given: &str, most: usize) -> String {
    let kept = given
        .chars()
        .filter(|each| *each == '\n' || !each.is_control());
    cut(kept.collect::<String>().trim(), most)
}

fn taken(root: &Path, kind: &str, given: &Value) -> Result<Taken, String> {
    let path = text(given, "path");
    let away = || format!("{path} is not a file of the task's results");
    let shelf = root.join(FOLDER).canonicalize().map_err(|_| away())?;
    let root = root.canonicalize().map_err(|_| away())?;
    let found = root.join(path).canonicalize().map_err(|_| away())?;
    if shelf != root.join(FOLDER) || !found.starts_with(&shelf) || !found.is_file() {
        return Err(away());
    }
    let ending = ending(path).ok_or_else(away)?;
    if fs::metadata(&found).map_or(0, |meta| meta.len()) > most(ending) as u64 {
        return Err(format!("{path} is too big"));
    }
    let bytes = fs::read(&found).map_err(|_| away())?;
    fits(kind, ending, &bytes).map_err(|why| format!("{path} {why}"))?;
    let seconds = whole(given, "seconds").unwrap_or(0);
    Ok(Taken {
        bytes,
        ending,
        name: plain(&text(given, "name").replace('\n', " "), NAME),
        seconds: seconds.clamp(0, LONGEST as i64) as u64,
    })
}

fn written(folder: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let file = folder.join(name);
    let mut options = OpenOptions::new();
    let opened = options.write(true).create_new(true).mode(0o600).open(&file);
    let done = opened.and_then(|mut opened| opened.write_all(bytes));
    done.map_err(|error| format!("cannot write {}: {error}", file.display()))
}

impl Flow {
    fn same(&self, card: &Card, (caption, taken): (&str, &[Taken])) -> bool {
        let Some(last) = rounds(card).last() else {
            return false;
        };
        let files = list(last, "files");
        let shelf = folder(&self.data, card.id());
        let held = |(file, taken): (&Value, &Taken)| {
            fs::read(shelf.join(text(file, "file"))).is_ok_and(|bytes| bytes == taken.bytes)
        };
        text(last, "caption") == caption
            && files.len() == taken.len()
            && files.iter().zip(taken).all(held)
    }

    fn round(&self, card: &Card, given: &Value) -> Result<Option<Value>, String> {
        let kind = made(card).unwrap_or("");
        let files = list(given, "files");
        if files.len() > FILES {
            return Err(format!("it named more than {FILES} files"));
        }
        let root = Path::new(card.text("worktree"));
        let all: Result<Vec<Taken>, String> =
            files.iter().map(|file| taken(root, kind, file)).collect();
        let all = all?;
        if all.iter().map(|each| each.bytes.len()).sum::<usize>() > WHOLE {
            return Err("its files are over 60 MB together".to_string());
        }
        let caption = plain(text(given, "caption"), CAPTION);
        if all.is_empty() || self.same(card, (&caption, &all)) {
            return Ok(None);
        }
        let shelf = folder(&self.data, card.id());
        private_folder(&shelf)?;
        let mut kept = Vec::new();
        for each in all {
            let file = format!("{}.{}", self.random.uuid(), each.ending);
            written(&shelf, &file, &each.bytes)?;
            kept.push(object(vec![
                ("file", string(file)),
                ("name", string(each.name)),
                ("seconds", figure(each.seconds)),
            ]));
        }
        Ok(Some(object(vec![
            ("at", figure(now())),
            ("kind", string(kind)),
            ("caption", string(caption)),
            ("files", Value::Array(kept)),
        ])))
    }

    pub(crate) fn shelved(&self, id: &str, ended: &Ended) {
        let (Some(given), Ok(card)) = (&ended.folded.made, self.card(id)) else {
            return;
        };
        if made(&card) != Some(text(given, "kind")) {
            return;
        }
        let round = match self.round(&card, given) {
            Ok(None) => return,
            Ok(Some(round)) => round,
            Err(why) => {
                let told = format!("The result was not kept: {why}");
                let note = marked_note("fail", &told);
                self.store.change(id, |card| card.push(note));
                return;
            }
        };
        let gone = self.store.change(id, |card| {
            let mut all = rounds(card).to_vec();
            all.push(round);
            let over = all.len().saturating_sub(ROUNDS);
            let gone = names(&all.drain(..over).collect::<Vec<_>>());
            card.set(KEPT, Value::Array(all));
            gone
        });
        for name in gone.unwrap_or_default() {
            let _ = fs::remove_file(folder(&self.data, id).join(name));
        }
        self.did(id, "task result", &[("kind", text(given, "kind"))]);
    }
}
