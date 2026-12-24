use crate::files;
use crate::value::string;
use json::Value;
use std::path::Path;

const FILE: &str = "barred.json";

pub fn all(home: &Path) -> Vec<String> {
    let kept = files::load(home, FILE);
    let list = kept.as_array().unwrap_or_default().iter();
    list.filter_map(Value::as_str).map(str::to_string).collect()
}

pub fn holds(home: &Path, id: &str) -> bool {
    all(home).iter().any(|each| each == id)
}

pub fn admit(home: &Path, id: &str, active: bool) -> Result<(), String> {
    let _changing = files::changing(home, FILE)?;
    let mut barred = all(home);
    barred.retain(|each| each != id);
    if !active {
        barred.push(id.to_string());
    }
    let kept = barred.iter().map(|each| string(each.as_str())).collect();
    files::store(home, FILE, &Value::Array(kept))
}

#[cfg(test)]
mod tests;
