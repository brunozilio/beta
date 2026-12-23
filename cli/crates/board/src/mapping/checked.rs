use crate::value::list;
use json::Value;

pub const CLUSTERS: usize = 12;
pub const NAME: usize = 60;
pub const LINE: usize = 140;
pub const CHANGES: usize = 3;
pub const FILES: usize = 200;
pub const ALL_FILES: usize = 1000;
pub const FLOWS: usize = 4;
pub const STEPS: usize = 12;
pub const CAPTURES: usize = 4;
pub const TOUCHES: usize = FLOWS * STEPS;
const PATH: usize = 1024;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Capture {
    pub before: Option<String>,
    pub after: Option<String>,
    pub caption: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cluster {
    pub name: String,
    pub changes: Vec<String>,
    pub files: Vec<String>,
    pub flows: Vec<(String, Vec<String>)>,
    pub touches: Vec<(String, usize)>,
    pub captures: Vec<Capture>,
    pub uncaptured: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Map {
    pub start: usize,
    pub clusters: Vec<Cluster>,
}

pub fn line(value: Option<&Value>, what: &str, longest: usize) -> Result<String, String> {
    let given = value.and_then(Value::as_str).unwrap_or("").trim();
    if given.is_empty() {
        return Err(format!("{what} is missing; give it as text"));
    }
    if given.chars().count() > longest || given.chars().any(char::is_control) {
        return Err(format!(
            "{what} must be one line of {longest} characters at most"
        ));
    }
    Ok(given.to_string())
}

pub fn path(value: Option<&Value>, what: &str) -> Result<String, String> {
    let given = value.and_then(Value::as_str).unwrap_or("");
    let refused = || {
        Err(format!(
            "{what} \"{given}\" is not a path inside the task's folder"
        ))
    };
    if given.is_empty() || given.len() > PATH || given.contains(['\0', '\\']) {
        return refused();
    }
    if given.chars().any(char::is_control) || given.ends_with('/') {
        return refused();
    }
    let plain = |part: &str| !matches!(part, "" | "." | "..");
    match given.split('/').all(plain) {
        true => Ok(given.to_string()),
        false => refused(),
    }
}

fn counted<'a>(
    value: &'a Value,
    key: &str,
    (least, most): (usize, usize),
) -> Result<&'a [Value], String> {
    let given = list(value, key);
    if given.len() < least || given.len() > most {
        return Err(format!("give {key} as a list of {least} to {most}"));
    }
    Ok(given)
}

fn lines(value: &Value, key: &str, most: usize) -> Result<Vec<String>, String> {
    let each = counted(value, key, (1, most))?.iter();
    each.map(|one| line(Some(one), key, LINE)).collect()
}

fn flow(value: &Value) -> Result<(String, Vec<String>), String> {
    let name = line(value.get("name"), "a flow's name", NAME)?;
    Ok((name, lines(value, "steps", STEPS)?))
}

fn touch(value: &Value, flows: &[(String, Vec<String>)]) -> Result<(String, usize), String> {
    let flow = line(value.get("flow"), "a touch's flow", NAME)?;
    let mut named = flows.iter().filter(|(name, _)| *name == flow);
    let steps = match (named.next(), named.next()) {
        (Some((_, steps)), None) => steps.len(),
        (None, _) => return Err(format!("a touch names {flow}, which is none of its flows")),
        (Some(_), Some(_)) => return Err(format!("two flows are named {flow}")),
    };
    let step = value.get("step").and_then(Value::as_f64).unwrap_or(0.0);
    if step.fract() != 0.0 || step < 1.0 || step > steps as f64 {
        return Err(format!(
            "a touch of {flow} must name a step from 1 to {steps}"
        ));
    }
    Ok((flow, step as usize))
}

fn capture(value: &Value) -> Result<Capture, String> {
    let side = |key: &str| match value.get(key) {
        None | Some(Value::Null) => Ok(None),
        given => path(given, key).map(Some),
    };
    let (before, after) = (side("before")?, side("after")?);
    if before.is_none() && after.is_none() {
        return Err("a capture names a before or an after picture, or both".to_string());
    }
    Ok(Capture {
        before,
        after,
        caption: optional(value, "caption", "a caption")?,
    })
}

fn optional(value: &Value, key: &str, what: &str) -> Result<String, String> {
    match value.get(key).and_then(Value::as_str) {
        None | Some("") => Ok(String::new()),
        Some(_) => line(value.get(key), what, LINE),
    }
}

fn cluster(value: &Value) -> Result<Cluster, String> {
    let name = line(value.get("name"), "a cluster's name", NAME)?;
    let files = counted(value, "files", (1, FILES))?.iter();
    let files = files.map(|one| path(Some(one), "file"));
    let flows = counted(value, "flows", (0, FLOWS))?.iter().map(flow);
    let flows = flows.collect::<Result<Vec<_>, _>>()?;
    let touches = counted(value, "touches", (0, TOUCHES))?.iter();
    let touches = touches.map(|one| touch(one, &flows));
    let captures = counted(value, "captures", (0, CAPTURES))?.iter();
    Ok(Cluster {
        changes: lines(value, "changes", CHANGES)?,
        files: files.collect::<Result<_, _>>()?,
        touches: touches.collect::<Result<_, _>>()?,
        flows,
        captures: captures.map(capture).collect::<Result<_, _>>()?,
        uncaptured: optional(value, "uncaptured", "uncaptured")?,
        name,
    })
}

fn once(clusters: &[Cluster]) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for file in clusters.iter().flat_map(|cluster| &cluster.files) {
        if seen.contains(&file.as_str()) {
            return Err(format!("{file} is in two clusters; put each file in one"));
        }
        seen.push(file);
    }
    if seen.len() > ALL_FILES {
        return Err(format!("name {ALL_FILES} files at most"));
    }
    let names = clusters.iter().map(|cluster| cluster.name.as_str());
    let mut names: Vec<&str> = names.collect();
    names.sort_unstable();
    match names.windows(2).find(|pair| pair[0] == pair[1]) {
        Some(pair) => Err(format!(
            "two clusters are named {}; name each its own",
            pair[0]
        )),
        None => Ok(()),
    }
}

pub fn read(value: &Value) -> Result<Map, String> {
    let clusters = counted(value, "clusters", (1, CLUSTERS))?.iter();
    let clusters = clusters.map(cluster).collect::<Result<Vec<_>, _>>()?;
    once(&clusters)?;
    let start = match value.get("start") {
        None | Some(Value::Null) => 0,
        given => {
            let name = line(given, "start", NAME)?;
            let found = clusters.iter().position(|cluster| cluster.name == name);
            found.ok_or_else(|| format!("start names {name}, which is no cluster"))?
        }
    };
    Ok(Map { start, clusters })
}
