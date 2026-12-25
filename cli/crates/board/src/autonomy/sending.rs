use crate::due::{ASKED, due};
use crate::flow::Flow;
use crate::store::private_folder;
use crate::value::text;
use json::Value;
use std::fs;
use std::path::PathBuf;

const FOLDER: &str = "sending";
pub(super) const MARK: &str = "mark";

pub fn asked(due: &Value) -> Option<&Value> {
    due.get(ASKED).filter(|asked| **asked != Value::Null)
}

impl Flow {
    fn marks(&self) -> PathBuf {
        self.data.join(FOLDER)
    }

    pub(super) fn makes_room_for_marks(&self) -> Result<(), String> {
        private_folder(&self.marks())
    }

    pub(super) fn marks_sent(&self, asked: &Value) -> Result<(), String> {
        let mark = self.marks().join(text(asked, MARK));
        let failed = |error| format!("cannot write {}: {error}", mark.display());
        fs::write(&mark, "").map_err(failed)
    }

    pub(crate) fn sent(&self, asked: &Value) -> bool {
        self.marks().join(text(asked, MARK)).is_file()
    }

    pub(crate) fn drops_old_marks(&self) {
        let marks = fs::read_dir(self.marks()).into_iter().flatten().flatten();
        let marks: Vec<PathBuf> = marks.map(|mark| mark.path()).collect();
        let all = self.store.all();
        let held = all.iter().filter_map(due).filter_map(asked);
        let held: Vec<PathBuf> = held
            .map(|asked| self.marks().join(text(asked, MARK)))
            .collect();
        for mark in marks.iter().filter(|mark| !held.contains(mark)) {
            let _ = fs::remove_file(mark);
        }
    }
}
