use super::action::Action;
use crate::project::frontmatter;
use crate::project::own::skill_name;
use json::Value;
use sdk::ports::Files;

pub const DOCUMENT: &str = "WORKFLOW.md";
pub const FLOW: &str = "flow.json";
const LARGEST: usize = 256 * 1024;
const LONGEST_DESCRIPTION: usize = 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Workflow {
    pub name: String,
    pub description: String,
    pub hint: String,
    pub notes: String,
    pub folder: String,
    pub version: u64,
    pub definition: Value,
    pub steps: Vec<(String, Action)>,
}

impl Workflow {
    pub fn action(&self, node: &str) -> Option<&Action> {
        let found = self.steps.iter().find(|(id, _)| id == node);
        found.map(|(_, action)| action)
    }
}

pub fn folder() -> String {
    format!("{}/workflows", toolbox::brand::folder())
}

fn whole(files: &dyn Files, path: &str) -> Result<String, String> {
    fits(files.read(path)?, path)
}

fn nodes_of_kind<'a>(definition: &'a Value, kind: &str) -> Vec<&'a str> {
    let nodes = definition.get("nodes").and_then(Value::as_array);
    let nodes = nodes.unwrap_or_default().iter();
    let wanted = nodes.filter(|node| node.get("kind").and_then(Value::as_str) == Some(kind));
    wanted
        .filter_map(|node| node.get("id").and_then(Value::as_str))
        .collect()
}

fn steps(given: Option<&Value>, definition: &Value) -> Result<Vec<(String, Action)>, String> {
    let given = given.and_then(Value::as_object).unwrap_or_default();
    let nodes = nodes_of_kind(definition, "step");
    if let Some(missing) = nodes
        .iter()
        .find(|node| !given.iter().any(|(id, _)| id == *node))
    {
        return Err(format!(
            "the step node {missing} has no entry in `steps`; say what it runs"
        ));
    }
    let mut found = Vec::new();
    for (id, value) in given {
        if !nodes.contains(&id.as_str()) {
            return Err(format!(
                "`steps` has {id}, which is no step node; remove it or add the node"
            ));
        }
        found.push((id.clone(), Action::read(value, id)?));
    }
    Ok(found)
}

fn version(given: Option<&Value>) -> Result<u64, String> {
    match given.map(Value::as_f64) {
        None => Ok(1),
        Some(Some(number)) if number >= 1.0 && number.fract() == 0.0 => Ok(number as u64),
        Some(_) => Err(format!("`version` in {FLOW} must be a whole number from 1")),
    }
}

type Defined = (Value, u64, Option<Value>);

fn definition(flow: Value, name: &str) -> Result<Defined, String> {
    let Value::Object(fields) = flow else {
        return Err(format!("{FLOW} must hold one JSON object"));
    };
    let version = version(flow_field(&fields, "version"))?;
    let mut kept = vec![
        ("name".to_string(), Value::String(name.to_string())),
        ("version".to_string(), Value::Number(version as f64)),
    ];
    let mut steps = None;
    for (key, value) in fields {
        match key.as_str() {
            "name" if value.as_str() != Some(name) => {
                return Err(format!(
                    "{FLOW} names the workflow {}; leave `name` out or make it {name}, the folder's name",
                    value.to_json()
                ));
            }
            "name" | "version" => {}
            "steps" => steps = Some(value),
            _ => kept.push((key, value)),
        }
    }
    Ok((Value::Object(kept), version, steps))
}

fn flow_field<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

fn fits(text: String, path: &str) -> Result<String, String> {
    match text.len() > LARGEST {
        true => Err(format!("{path} is larger than {} KB", LARGEST / 1024)),
        false => Ok(text),
    }
}

pub fn read(files: &dyn Files, folder: &str) -> Result<Workflow, String> {
    let folder = folder.trim_end_matches('/');
    let name = folder.rsplit('/').next().unwrap_or(folder);
    let document = whole(files, &format!("{folder}/{DOCUMENT}"))?;
    let flow = whole(files, &format!("{folder}/{FLOW}"))?;
    parsed(name, folder, &document, &flow)
}

pub fn parsed(name: &str, folder: &str, document: &str, flow: &str) -> Result<Workflow, String> {
    if !skill_name(name) {
        return Err(format!(
            "`{name}` cannot name a workflow; use 1 to 64 lowercase letters or digits with single `-` between them"
        ));
    }
    let document = fits(document.to_string(), DOCUMENT)?;
    let flow = fits(flow.to_string(), FLOW)?;
    let document =
        frontmatter::parse(&document).map_err(|problem| format!("{DOCUMENT}: {problem}"))?;
    if document.text("name").is_some_and(|given| given != name) {
        return Err(format!("{DOCUMENT} must be named {name}, like its folder"));
    }
    let description = document.text("description").unwrap_or("").to_string();
    if description.is_empty() || description.len() > LONGEST_DESCRIPTION {
        return Err(format!(
            "{DOCUMENT} needs a `description` of 1 to {LONGEST_DESCRIPTION} characters"
        ));
    }
    let flow = json::parse(&flow).map_err(|problem| format!("{FLOW} is not JSON: {problem}"))?;
    let (definition, version, given) = definition(flow, name)?;
    let steps = steps(given.as_ref(), &definition)?;
    Ok(Workflow {
        name: name.to_string(),
        description,
        hint: document.text("argument-hint").unwrap_or("").to_string(),
        notes: document.body,
        folder: folder.to_string(),
        version,
        definition,
        steps,
    })
}

#[cfg(test)]
pub(crate) mod tests;
