use super::huggingface::Wanted;
use sdk::ports::{Alive, Item};
use sdk::{Ctx, Local, Model, Run};

const PARTS: usize = 2;

pub fn repo_of(name: &str) -> Result<Wanted, String> {
    let mut parts = name.split("--");
    let (owner, repo) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if owner.is_empty() || repo.is_empty() {
        return Err(format!(
            "{name} does not say which Hugging Face model it is"
        ));
    }
    let rest: Vec<&str> = parts.collect();
    Ok(Wanted {
        repo: format!("{owner}/{repo}"),
        quant: Some(rest.join("--")).filter(|quant| !quant.is_empty()),
    })
}

fn run_of(alive: Option<&Alive>) -> Option<Run> {
    let alive = alive?;
    match alive.state.as_str() {
        "starting" => Some(Run::Starting),
        "running" if alive.busy => Some(Run::Answering),
        "running" => Some(Run::Running),
        _ => None,
    }
}

pub fn local_of(item: &Item, alive: Option<&Alive>) -> Local {
    let parts: Vec<&str> = item.name.split("--").collect();
    let name = if parts.len() > PARTS {
        parts[PARTS..].join(" ")
    } else {
        parts
            .get(1)
            .map_or(item.name.clone(), |each| (*each).to_string())
    };
    let bytes: u64 = item.files.iter().map(|file| file.bytes).sum();
    let installed = item.state == "installed";
    Local {
        key: item.name.clone(),
        name,
        detail: parts[..parts.len().min(PARTS)].join("/"),
        state: item.state.clone(),
        reason: item.reason.clone().filter(|reason| !reason.is_empty()),
        received: item.received,
        total: item.total,
        bytes: if installed && bytes > 0 {
            Some(bytes)
        } else {
            item.total
        },
        run: if installed { run_of(alive) } else { None },
    }
}

pub fn locals_of(ctx: &Ctx, models: &[Item]) -> Vec<Local> {
    let alive = ctx.process.list().unwrap_or_default();
    models
        .iter()
        .map(|item| local_of(item, alive.iter().find(|each| each.key == item.name)))
        .collect()
}

pub fn removed(ctx: &Ctx, models: &[Item], key: &str) -> Result<(), String> {
    if !models.iter().any(|item| item.name == key) {
        return Err(format!("there is no model {key} here"));
    }
    ctx.process.stop(key, None, 0)?;
    ctx.install.remove(key)
}

pub fn item_json(item: &Item) -> json::Value {
    use crate::jv::Jx;
    use crate::obj;
    let files: Vec<json::Value> = item
        .files
        .iter()
        .map(|file| obj! { "path" => file.path.as_str(), "bytes" => file.bytes })
        .collect();
    let mut found = obj! {
        "name" => item.name.as_str(),
        "state" => item.state.as_str(),
        "received" => item.received,
        "files" => files,
    };
    if let Some(reason) = &item.reason {
        crate::jv::Jv::set(&mut found, "reason", reason.as_str().jx());
    }
    if let Some(total) = item.total {
        crate::jv::Jv::set(&mut found, "total", total.jx());
    }
    found
}

pub fn item_of(value: &json::Value) -> Option<Item> {
    use crate::jv::Jv;
    let name = value.text("name");
    if name.is_empty() {
        return None;
    }
    let count = |key: &str| value.number(key).filter(|n| *n >= 0.0).map(|n| n as u64);
    Some(Item {
        name: name.to_string(),
        state: value.text("state").to_string(),
        reason: Some(value.text("reason").to_string()).filter(|reason| !reason.is_empty()),
        received: count("received").unwrap_or(0),
        total: count("total"),
        files: value
            .list("files")
            .iter()
            .map(|file| sdk::ports::Stored {
                path: file.text("path").to_string(),
                bytes: file
                    .number("bytes")
                    .filter(|n| *n >= 0.0)
                    .map_or(0, |n| n as u64),
            })
            .collect(),
    })
}

pub fn label_of(item: &Item) -> String {
    let rest: Vec<&str> = item.name.split("--").skip(1).collect();
    let name = if rest.is_empty() {
        item.name.clone()
    } else {
        rest.join(" ")
    };
    if item.state == "installed" {
        return name;
    }
    let failed = item.state == "failed" || (item.state == "paused" && item.reason.is_some());
    if failed {
        let reason = item.reason.as_deref().unwrap_or("failed");
        return format!("{name} ({reason})");
    }
    let percent = item
        .total
        .filter(|total| *total > 0)
        .map_or(0, |total| 100 * item.received / total);
    format!("{name} ({percent}%)")
}

pub fn tier_of(weight: &str, models: &[Model]) -> Option<String> {
    let sized: Vec<(&str, u64)> = models
        .iter()
        .filter_map(|model| {
            let caps = model.capabilities.as_ref().filter(|caps| caps.complete)?;
            Some((model.id.as_str(), caps.bytes.filter(|bytes| *bytes > 0)?))
        })
        .collect();
    let light = weight == "light";
    sized
        .iter()
        .copied()
        .reduce(|kept, each| {
            if (light && each.1 < kept.1) || (!light && each.1 > kept.1) {
                each
            } else {
                kept
            }
        })
        .map(|(id, _)| id.to_string())
}

pub fn plain_part(text: &str) -> String {
    let mut out = String::new();
    let mut pending = false;
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
            out.push(c);
            pending = false;
        } else if !pending {
            out.push('_');
            pending = true;
        }
    }
    let dots = out.chars().take_while(|c| *c == '.').count();
    if dots > 0 {
        out = format!("_{}", &out[dots..]);
    }
    out
}
