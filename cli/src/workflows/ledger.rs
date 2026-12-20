use crate::store::lock::locked;
use crate::watches::{field, object, text};
use json::Value;
use sdk::ports::Files;

const JOURNAL: &str = "journal.jsonl";
const RECORD: &str = "run.json";
const LOG: &str = "log.txt";
const SHOWN_LOG: usize = 8 * 1024;
const LONGEST_ID: usize = 256;

pub const RUNNING: &str = "running";
pub const PARKED: &str = "parked";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Record {
    pub run: String,
    pub workflow: String,
    pub folder: String,
    pub status: String,
    pub wake_ms: i64,
    pub signals: Vec<String>,
    pub output: String,
    pub failure: String,
    pub started_ms: i64,
    pub updated_ms: i64,
    pub digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    Conflict(String),
    Failed(String),
}

pub struct Ledger<'a> {
    pub files: &'a dyn Files,
    pub home: &'a str,
}

pub fn checked(run: &str) -> Result<(), String> {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.:@/".contains(&byte);
    let parts_fit = run
        .split('/')
        .all(|part| !part.is_empty() && part != "." && part != "..");
    match !run.is_empty() && run.len() <= LONGEST_ID && run.bytes().all(allowed) && parts_fit {
        true => Ok(()),
        false => Err(format!(
            "`{run}` is not a run id; use up to {LONGEST_ID} letters, digits and - _ . : @ /"
        )),
    }
}

fn encoded(run: &str) -> String {
    let mut out = String::with_capacity(run.len());
    for byte in run.bytes() {
        match byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' {
            true => out.push(byte as char),
            false => out.push_str(&format!("%{byte:02x}")),
        }
    }
    out
}

fn number(value: &Value, key: &str) -> i64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0) as i64
}

impl Record {
    pub fn read(value: &Value) -> Record {
        let owned = |key: &str| field(value, key).to_string();
        let signals = value.get("signals").and_then(Value::as_array);
        let signals = signals.unwrap_or_default().iter();
        Record {
            run: owned("run"),
            workflow: owned("workflow"),
            folder: owned("folder"),
            status: owned("status"),
            wake_ms: number(value, "wake"),
            signals: signals
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
            output: owned("output"),
            failure: owned("failure"),
            started_ms: number(value, "started"),
            updated_ms: number(value, "updated"),
            digest: owned("digest"),
        }
    }

    pub fn value(&self) -> Value {
        let signals = self.signals.iter().map(|name| text(name)).collect();
        object(vec![
            ("run", text(&self.run)),
            ("workflow", text(&self.workflow)),
            ("folder", text(&self.folder)),
            ("status", text(&self.status)),
            ("wake", Value::Number(self.wake_ms as f64)),
            ("signals", Value::Array(signals)),
            ("output", text(&self.output)),
            ("failure", text(&self.failure)),
            ("started", Value::Number(self.started_ms as f64)),
            ("updated", Value::Number(self.updated_ms as f64)),
            ("digest", text(&self.digest)),
        ])
    }

    pub fn said(&self) -> String {
        let run = &self.run;
        match self.status.as_str() {
            "completed" => format!("{run} completed: {}", self.output),
            "failed" => format!("{run} failed: {}", self.failure),
            PARKED if !self.signals.is_empty() => {
                format!("{run} waits for the signal {}", self.signals.join(", "))
            }
            PARKED => format!("{run} waits for its timer"),
            other => format!("{run} is {other}"),
        }
    }

    pub fn ended(&self) -> bool {
        !matches!(self.status.as_str(), RUNNING | PARKED)
    }
}

impl Ledger<'_> {
    pub fn folder(&self) -> String {
        format!("{}/workflows/runs", self.home.trim_end_matches('/'))
    }

    pub(super) fn path(&self, run: &str, file: &str) -> Result<String, String> {
        checked(run)?;
        Ok(format!("{}/{}/{file}", self.folder(), encoded(run)))
    }

    pub fn entries(&self, run: &str) -> Result<Vec<Value>, String> {
        let path = self.path(run, JOURNAL)?;
        if !self.files.exists(&path) {
            return Ok(Vec::new());
        }
        let text = self.files.read(&path)?;
        let lines = text.lines().filter(|line| !line.trim().is_empty());
        Ok(lines.filter_map(|line| json::parse(line).ok()).collect())
    }

    pub fn append(&self, run: &str, expected: u64, entries: &[Value]) -> Result<(), Refused> {
        let path = self.path(run, JOURNAL).map_err(Refused::Failed)?;
        let appended = locked(self.files, &path, || {
            Ok(self.appended(run, expected, entries))
        });
        appended.map_err(Refused::Failed)?
    }

    fn appended(&self, run: &str, expected: u64, entries: &[Value]) -> Result<(), Refused> {
        let held = self.entries(run).map_err(Refused::Failed)?;
        let last = held.last().map_or(0, |entry| number(entry, "seq") as u64);
        if last != expected {
            return Err(Refused::Conflict(format!(
                "{run} ends at {last}, not {expected}"
            )));
        }
        let lines: String = entries
            .iter()
            .map(|entry| format!("{}\n", entry.to_json()))
            .collect();
        let path = self.path(run, JOURNAL).map_err(Refused::Failed)?;
        self.files.append(&path, &lines).map_err(Refused::Failed)
    }

    pub fn note(&self, run: &str, line: &str) -> Result<(), String> {
        self.files
            .append(&self.path(run, LOG)?, &format!("{line}\n"))
    }

    pub fn log(&self, run: &str) -> String {
        let read = self.path(run, LOG).and_then(|path| self.files.read(&path));
        let text = read.unwrap_or_default();
        let mut start = text.len().saturating_sub(SHOWN_LOG);
        while !text.is_char_boundary(start) {
            start += 1;
        }
        text[start..].to_string()
    }

    pub fn record(&self, run: &str) -> Result<Record, String> {
        let path = self.path(run, RECORD)?;
        if !self.files.exists(&path) {
            return Err(format!(
                "no workflow run is named {run}; list them with `workflow list`"
            ));
        }
        let read = json::parse(&self.files.read(&path)?)
            .map_err(|_| format!("{path} is not JSON; fix or remove it"))?;
        Ok(Record::read(&read))
    }

    pub fn keep(&self, record: &Record) -> Result<(), String> {
        let path = self.path(&record.run, RECORD)?;
        self.files.write(&path, &record.value().to_indented(2))
    }

    pub fn records(&self) -> Vec<Record> {
        let entries = self.files.list(&self.folder()).unwrap_or_default();
        let mut found: Vec<Record> = entries
            .into_iter()
            .filter(|entry| entry.folder)
            .filter_map(|entry| self.files.read(&format!("{}/{RECORD}", entry.path)).ok())
            .filter_map(|text| json::parse(&text).ok())
            .map(|value| Record::read(&value))
            .filter(|record| !record.run.is_empty())
            .collect();
        found.sort_by_key(|one| std::cmp::Reverse(one.started_ms));
        found
    }

    pub fn due(&self, now_ms: i64) -> Vec<Record> {
        let waiting = self.records().into_iter().filter(|record| {
            record.status == PARKED && record.wake_ms > 0 && record.wake_ms <= now_ms
        });
        waiting.collect()
    }
}

#[cfg(test)]
mod tests;
