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
const PICTURES: [&str; 7] = [".png", ".jpg", ".jpeg", ".gif", ".webp", ".mp4", ".webm"];

#[derive(Debug, Default, PartialEq)]
pub struct Counted {
    pub clusters: usize,
    pub files: usize,
    pub pictures: Vec<String>,
}

fn items<'a>(
    value: &'a Value,
    key: &str,
    (least, most): (usize, usize),
) -> Result<&'a [Value], String> {
    let given = match value.get(key) {
        None | Some(Value::Null) => &[][..],
        Some(Value::Array(given)) => given.as_slice(),
        Some(_) => return Err(format!("{key} must be a list")),
    };
    if given.len() < least || given.len() > most {
        return Err(format!("give {key} as a list of {least} to {most}"));
    }
    Ok(given)
}

fn line(value: Option<&Value>, what: &str, longest: usize) -> Result<String, String> {
    let given = value.and_then(Value::as_str).unwrap_or("").trim();
    if given.is_empty() {
        return Err(format!("{what} is missing; give it as text"));
    }
    if given.chars().count() > longest || given.chars().any(char::is_control) {
        return Err(format!(
            "{what} must be one line of {longest} characters at most: \"{given}\""
        ));
    }
    Ok(given.to_string())
}

pub fn path(value: Option<&Value>, what: &str) -> Result<String, String> {
    let given = value.and_then(Value::as_str).unwrap_or("");
    let plain = |part: &str| !matches!(part, "" | "." | "..");
    let fine = given.len() <= PATH
        && !given.contains(['\0', '\\'])
        && !given.chars().any(char::is_control);
    if !fine || !given.split('/').all(plain) {
        return Err(format!(
            "{what} \"{given}\" must be a path relative to the workspace, as git diff names it, without . or .. parts"
        ));
    }
    Ok(given.to_string())
}

fn picture(value: Option<&Value>, what: &str) -> Result<Option<String>, String> {
    if matches!(value, None | Some(Value::Null)) {
        return Ok(None);
    }
    let found = path(value, what)?;
    let lower = found.to_lowercase();
    match PICTURES.iter().any(|ending| lower.ends_with(ending)) {
        true => Ok(Some(found)),
        false => Err(format!(
            "{what} \"{found}\" must be a PNG, JPEG, GIF or WebP screenshot, or an MP4 or WebM recording"
        )),
    }
}

fn captures(cluster: &Value, counted: &mut Counted) -> Result<(), String> {
    for capture in items(cluster, "captures", (0, CAPTURES))? {
        let before = picture(capture.get("before"), "before")?;
        let after = picture(capture.get("after"), "after")?;
        if before.is_none() && after.is_none() {
            return Err("a capture names a before or an after screenshot, or both".to_string());
        }
        if let Some(Value::String(caption)) = capture.get("caption")
            && !caption.is_empty()
        {
            line(capture.get("caption"), "a caption", LINE)?;
        }
        counted.pictures.extend(before.into_iter().chain(after));
    }
    Ok(())
}

fn touches(cluster: &Value, flows: &[(String, usize)]) -> Result<(), String> {
    for touch in items(cluster, "touches", (0, TOUCHES))? {
        let flow = line(touch.get("flow"), "a touch's flow", NAME)?;
        let named: Vec<usize> = flows
            .iter()
            .filter(|(name, _)| *name == flow)
            .map(|(_, steps)| *steps)
            .collect();
        let steps = match named.as_slice() {
            [steps] => *steps,
            [] => {
                return Err(format!(
                    "a touch names the flow {flow}, which is none of its cluster's flows; name one of them"
                ));
            }
            _ => {
                return Err(format!(
                    "two flows are named {flow}; name each its own to say which steps change"
                ));
            }
        };
        let step = touch.get("step").and_then(Value::as_f64).unwrap_or(0.0);
        if step.fract() != 0.0 || step < 1.0 || step > steps as f64 {
            return Err(format!(
                "a touch of {flow} must name a step from 1 to {steps}"
            ));
        }
    }
    Ok(())
}

fn cluster(
    cluster: &Value,
    seen: &mut Vec<String>,
    counted: &mut Counted,
) -> Result<String, String> {
    let name = line(cluster.get("name"), "a cluster's name", NAME)?;
    for change in items(cluster, "changes", (1, CHANGES))? {
        line(Some(change), "a change", LINE)?;
    }
    for file in items(cluster, "files", (1, FILES))? {
        let file = path(Some(file), "file")?;
        if seen.contains(&file) {
            return Err(format!(
                "{file} is in two clusters; put each changed file in exactly one"
            ));
        }
        seen.push(file);
    }
    let mut flows = Vec::new();
    for flow in items(cluster, "flows", (0, FLOWS))? {
        let name = line(flow.get("name"), "a flow's name", NAME)?;
        let steps = items(flow, "steps", (1, STEPS))?;
        for step in steps {
            line(Some(step), "a step", LINE)?;
        }
        flows.push((name, steps.len()));
    }
    touches(cluster, &flows)?;
    captures(cluster, counted)?;
    let why = cluster.get("uncaptured");
    if !matches!(why, None | Some(Value::Null)) && why.and_then(Value::as_str) != Some("") {
        line(why, "uncaptured", LINE)?;
    }
    Ok(name)
}

pub fn checked(input: &Value) -> Result<Counted, String> {
    let mut counted = Counted::default();
    let mut seen = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for each in items(input, "clusters", (1, CLUSTERS))? {
        let name = cluster(each, &mut seen, &mut counted)?;
        if names.contains(&name) {
            return Err(format!("two clusters are named {name}; name each its own"));
        }
        names.push(name);
    }
    if seen.len() > ALL_FILES {
        return Err(format!("name {ALL_FILES} files at most"));
    }
    if !matches!(input.get("start"), None | Some(Value::Null)) {
        let start = line(input.get("start"), "start", NAME)?;
        if !names.contains(&start) {
            return Err(format!(
                "start names {start}, which is no cluster; give one cluster's name"
            ));
        }
    }
    counted.clusters = names.len();
    counted.files = seen.len();
    Ok(counted)
}
