use super::{Watch, field, named, object, text};
use json::Value;
use sdk::ports::Files;

const KEPT_RUNS: usize = 50;
const ADDRESS: &str = "_address";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    pub last_ms: i64,
    pub seen: Vec<String>,
    pub error: String,
    pub cursor: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Run {
    pub id: String,
    pub started_ms: i64,
    pub title: String,
    pub source: String,
    pub event: String,
    pub session: String,
    pub error: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Address {
    pub url: String,
    pub problem: String,
}

pub struct Shelf<'a> {
    pub files: &'a dyn Files,
    pub home: &'a str,
}

fn number(value: &Value, key: &str) -> i64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0) as i64
}

fn parsed(files: &dyn Files, path: &str) -> Result<Value, String> {
    let read = files.read(path)?;
    json::parse(&read).map_err(|_| format!("{path} is not JSON; fix or remove it"))
}

impl Run {
    fn read(value: &Value) -> Run {
        let owned = |key: &str| field(value, key).to_string();
        Run {
            id: owned("id"),
            started_ms: number(value, "started"),
            title: owned("title"),
            source: owned("source"),
            event: owned("event"),
            session: owned("session"),
            error: owned("error"),
        }
    }

    fn value(&self) -> Value {
        object(vec![
            ("id", text(&self.id)),
            ("started", Value::Number(self.started_ms as f64)),
            ("title", text(&self.title)),
            ("source", text(&self.source)),
            ("event", text(&self.event)),
            ("session", text(&self.session)),
            ("error", text(&self.error)),
        ])
    }
}

impl Shelf<'_> {
    fn root(&self) -> String {
        format!("{}/watches", self.home)
    }

    fn definition(&self, name: &str) -> String {
        format!("{}/{name}.json", self.root())
    }

    fn tally_file(&self, name: &str) -> String {
        format!("{}/{name}/tally.json", self.root())
    }

    fn runs_folder(&self, name: &str) -> String {
        format!("{}/{name}/runs", self.root())
    }

    pub fn all(&self) -> (Vec<Watch>, Vec<String>) {
        let entries = self.files.list(&self.root()).unwrap_or_default();
        let defined = entries
            .iter()
            .filter(|entry| !entry.folder && entry.path.ends_with(".json"));
        let mut watches = Vec::new();
        let mut problems = Vec::new();
        for entry in defined {
            match parsed(self.files, &entry.path).and_then(|value| Watch::read(&value)) {
                Ok(watch) => watches.push(watch),
                Err(problem) => problems.push(problem),
            }
        }
        (watches, problems)
    }

    pub fn get(&self, name: &str) -> Result<Watch, String> {
        named(name)?;
        Watch::read(&parsed(self.files, &self.definition(name))?)
    }

    pub fn save(&self, watch: &Watch) -> Result<(), String> {
        named(&watch.name)?;
        self.files
            .write(&self.definition(&watch.name), &watch.value().to_json())
    }

    pub fn remove(&self, name: &str) -> Result<(), String> {
        named(name)?;
        for run in self.runs(name) {
            self.files
                .remove(&format!("{}/{}.json", self.runs_folder(name), run.id))?;
        }
        let folder = format!("{}/{name}", self.root());
        for path in [self.runs_folder(name), self.tally_file(name), folder] {
            if self.files.exists(&path) {
                self.files.remove(&path)?;
            }
        }
        self.files.remove(&self.definition(name))
    }

    pub fn tally(&self, name: &str) -> Tally {
        let Ok(value) = parsed(self.files, &self.tally_file(name)) else {
            return Tally::default();
        };
        let seen = value.get("seen").and_then(Value::as_array).unwrap_or(&[]);
        Tally {
            last_ms: number(&value, "last"),
            seen: seen
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
            error: field(&value, "error").to_string(),
            cursor: field(&value, "cursor").to_string(),
        }
    }

    pub fn keep_tally(&self, name: &str, tally: &Tally) -> Result<(), String> {
        let seen = tally.seen.iter().map(|key| text(key)).collect();
        let value = object(vec![
            ("last", Value::Number(tally.last_ms as f64)),
            ("seen", Value::Array(seen)),
            ("error", text(&tally.error)),
            ("cursor", text(&tally.cursor)),
        ]);
        self.files.write(&self.tally_file(name), &value.to_json())
    }

    pub fn address(&self) -> Address {
        let path = format!("{}/{ADDRESS}", self.root());
        let Ok(value) = parsed(self.files, &path) else {
            return Address::default();
        };
        Address {
            url: field(&value, "url").to_string(),
            problem: field(&value, "problem").to_string(),
        }
    }

    pub fn keep_address(&self, address: &Address) -> Result<(), String> {
        let value = object(vec![
            ("url", text(&address.url)),
            ("problem", text(&address.problem)),
        ]);
        let path = format!("{}/{ADDRESS}", self.root());
        self.files.write(&path, &value.to_json())
    }

    pub fn runs(&self, name: &str) -> Vec<Run> {
        let entries = self.files.list(&self.runs_folder(name)).unwrap_or_default();
        let mut runs: Vec<Run> = entries
            .iter()
            .filter(|entry| !entry.folder && entry.path.ends_with(".json"))
            .filter_map(|entry| parsed(self.files, &entry.path).ok())
            .map(|value| Run::read(&value))
            .filter(|run| !run.id.is_empty())
            .collect();
        runs.sort_by(|a, b| b.id.cmp(&a.id));
        runs
    }

    pub fn run(&self, name: &str, id: &str) -> Result<Run, String> {
        named(name)?;
        if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit() || byte == b'-') {
            return Err(format!("`{id}` is not a run of the watch {name}"));
        }
        let path = format!("{}/{id}.json", self.runs_folder(name));
        Ok(Run::read(&parsed(self.files, &path)?))
    }

    pub fn keep_run(&self, name: &str, run: &Run) -> Result<(), String> {
        named(name)?;
        let folder = self.runs_folder(name);
        self.files
            .write(&format!("{folder}/{}.json", run.id), &run.value().to_json())?;
        for old in self.runs(name).iter().skip(KEPT_RUNS) {
            self.files.remove(&format!("{folder}/{}.json", old.id))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::watches::tests::polling;
    use testkit::Memory;

    fn run(id: &str) -> Run {
        Run {
            id: id.to_string(),
            started_ms: 7,
            title: "API errors".to_string(),
            source: "datadog".to_string(),
            event: "{}".to_string(),
            session: "s1".to_string(),
            error: String::new(),
        }
    }

    #[test]
    fn watches_runs_and_tallies_are_kept_under_the_home() {
        let files = Memory::default();
        let shelf = Shelf {
            files: &files,
            home: "/h",
        };
        shelf.save(&polling()).unwrap();
        files.write("/h/watches/broken.json", "{").unwrap();
        let (watches, problems) = shelf.all();
        assert_eq!(watches, vec![polling()]);
        assert_eq!(
            problems,
            vec!["/h/watches/broken.json is not JSON; fix or remove it"]
        );
        let tally = Tally {
            last_ms: 9,
            seen: vec!["1".to_string()],
            error: "down".to_string(),
            cursor: "c9".to_string(),
        };
        shelf.keep_tally("datadog-sre", &tally).unwrap();
        assert_eq!(shelf.tally("datadog-sre"), tally);
        shelf
            .keep_run("datadog-sre", &run("0000000000001-0"))
            .unwrap();
        shelf
            .keep_run("datadog-sre", &run("0000000000002-0"))
            .unwrap();
        let ids: Vec<String> = shelf
            .runs("datadog-sre")
            .into_iter()
            .map(|run| run.id)
            .collect();
        assert_eq!(ids, ["0000000000002-0", "0000000000001-0"]);
        assert_eq!(
            shelf.run("datadog-sre", "0000000000001-0"),
            Ok(run("0000000000001-0"))
        );
        assert!(shelf.run("datadog-sre", "../x").is_err());
        assert_eq!(shelf.address(), Address::default());
        let address = Address {
            url: "https://hooks.example.com".to_string(),
            problem: String::new(),
        };
        shelf.keep_address(&address).unwrap();
        assert_eq!(shelf.address(), address);
        assert_eq!(shelf.all().0, vec![polling()]);
        shelf.remove("datadog-sre").unwrap();
        assert!(shelf.get("datadog-sre").is_err());
        assert!(shelf.runs("datadog-sre").is_empty());
    }

    #[test]
    fn only_the_latest_runs_are_kept() {
        let files = Memory::default();
        let shelf = Shelf {
            files: &files,
            home: "/h",
        };
        for at in 0..KEPT_RUNS + 3 {
            shelf.keep_run("w", &run(&format!("{at:013}-0"))).unwrap();
        }
        let runs = shelf.runs("w");
        assert_eq!(runs.len(), KEPT_RUNS);
        assert_eq!(
            runs.last().map(|run| run.id.as_str()),
            Some("0000000000003-0")
        );
    }
}
