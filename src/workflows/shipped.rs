use super::found::Found;
use super::read::parsed;
use crate::project::own::skill_name;
use json::Value;
use sdk::ports::Files;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shipped {
    pub name: String,
    pub document: String,
    pub flow: String,
}

fn shelf(home: &str) -> String {
    format!("{}/workflows/plugins", home.trim_end_matches('/'))
}

fn installed(files: &dyn Files, home: &str, plugin: &str) -> bool {
    let home = home.trim_end_matches('/');
    files.exists(&format!("{home}/plugins/{plugin}/plugin.toml"))
}

fn kept(shipped: &Shipped) -> Value {
    let text = |value: &str| Value::String(value.to_string());
    Value::Object(vec![
        ("name".to_string(), text(&shipped.name)),
        ("document".to_string(), text(&shipped.document)),
        ("flow".to_string(), text(&shipped.flow)),
    ])
}

pub fn shelve(
    files: &dyn Files,
    home: &str,
    plugin: &str,
    shipped: &[Shipped],
) -> Result<(), String> {
    if !skill_name(plugin) {
        return Err(format!("`{plugin}` cannot name a plugin's workflows"));
    }
    let path = format!("{}/{plugin}.json", shelf(home));
    if shipped.is_empty() {
        return match files.exists(&path) {
            true => files.remove(&path),
            false => Ok(()),
        };
    }
    let listed = Value::Array(shipped.iter().map(kept).collect());
    files.write(&path, &listed.to_indented(2))
}

fn taken(files: &dyn Files, path: &str, found: &mut Found) -> Result<(), String> {
    let listed = json::parse(&files.read(path)?).map_err(|problem| problem.to_string())?;
    let field = |entry: &Value, key: &str| {
        let value = entry.get(key).and_then(Value::as_str);
        value.unwrap_or_default().to_string()
    };
    for entry in listed.as_array().unwrap_or_default() {
        let name = field(entry, "name");
        let read = parsed(
            &name,
            path,
            &field(entry, "document"),
            &field(entry, "flow"),
        );
        match read {
            Ok(workflow) => found.workflows.push(workflow),
            Err(why) => found
                .problems
                .push(format!("skipped the workflow {name} of {path}: {why}")),
        }
    }
    Ok(())
}

pub fn shipped(files: &dyn Files, home: &str) -> Found {
    let mut found = Found::default();
    if home.trim().is_empty() {
        return found;
    }
    let mut entries = files.list(&shelf(home)).unwrap_or_default();
    entries.sort_by(|one, other| one.path.cmp(&other.path));
    for entry in entries.into_iter().filter(|entry| !entry.folder) {
        let file = entry.path.rsplit('/').next().unwrap_or_default();
        let Some(plugin) = file.strip_suffix(".json") else {
            continue;
        };
        if !installed(files, home, plugin) {
            continue;
        }
        if let Err(why) = taken(files, &entry.path, &mut found) {
            found
                .problems
                .push(format!("skipped the workflows in {}: {why}", entry.path));
        }
    }
    found
}

#[cfg(test)]
mod tests;
