use super::client::{NOT_RUNNING, REPLY_WAIT, asked, control};
use crate::value::{string, text, whole};
use json::Value;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overview {
    pub version: String,
    pub pid: u64,
    pub started: u64,
    pub sessions: u64,
    pub working: u64,
    pub phone: u64,
    pub pages: Vec<String>,
    pub web: String,
}

pub fn overview(home: &Path) -> Result<Overview, String> {
    let status = control(home, "status", None)?;
    let pages = status.get("pages").and_then(Value::as_array);
    let pages = pages.unwrap_or_default().iter().filter_map(Value::as_str);
    let figure = |key: &str| whole(&status, key).unwrap_or(0);
    Ok(Overview {
        version: text(&status, "version").to_string(),
        pid: figure("pid"),
        started: figure("started"),
        sessions: figure("sessions"),
        working: figure("working"),
        phone: figure("phone"),
        web: text(&status, "web").to_string(),
        pages: pages.map(str::to_string).collect(),
    })
}

pub fn working(home: &Path) -> Result<u64, String> {
    match overview(home) {
        Err(problem) if problem == NOT_RUNNING => Ok(0),
        found => found.map(|found| found.working),
    }
}

pub fn updates(home: &Path, step: &str) -> Result<String, String> {
    let given = vec![("step", string(step))];
    match asked(home, ("update", given), REPLY_WAIT) {
        Err(problem) if problem == NOT_RUNNING => Ok("0".to_string()),
        found => found.map(|found| text(&found, "said").to_string()),
    }
}
