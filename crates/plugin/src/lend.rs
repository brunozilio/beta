use crate::codec::{Fields, get};
use crate::peer::{Answer, Fault};
use json::Value;
use sdk::{Question, ToolCtx};

const MOST_QUESTIONS: usize = 40;

pub const LENT: [&str; 7] = [
    "files.read",
    "files.exists",
    "files.list",
    "front.ask",
    "front.attended",
    "clock.now_ms",
    "random.uuid",
];

fn inside(root: &str, path: &str) -> Result<String, Fault> {
    let root = root.trim_end_matches('/');
    let parts = path.split('/').skip(1);
    let climbs = parts.clone().any(|part| part == ".." || part == ".");
    let under = path == root || path.starts_with(&format!("{root}/"));
    if !path.starts_with('/') || climbs || !under || root.is_empty() {
        return Err(Fault::from(format!(
            "{path} is outside {root}; a plugin reads only absolute paths inside the workspace, without . or .."
        )));
    }
    Ok(path.trim_end_matches('/').to_string())
}

fn path(ctx: &ToolCtx, params: &Value, name: &str) -> Result<String, Fault> {
    let asked: String = get(params, name).map_err(Fault::from)?;
    inside(ctx.root, &asked)
}

fn listed(ctx: &ToolCtx, folder: &str) -> Answer {
    let entries = ctx.files.list(folder).map_err(Fault::from)?;
    let each = |entry: &sdk::ports::Entry| {
        Fields::new()
            .with("path", &entry.path)
            .with("folder", &entry.folder)
            .done()
    };
    Ok(Value::Array(entries.iter().map(each).collect()))
}

struct Asked {
    header: String,
    text: String,
    choices: Vec<(String, String)>,
    multi: bool,
}

fn asked(value: &Value) -> Result<Asked, String> {
    let choices: Vec<Vec<String>> = get(value, "choices")?;
    let pair = |each: Vec<String>| match <[String; 2]>::try_from(each) {
        Ok([label, about]) => Ok((label, about)),
        Err(_) => Err("front.ask: each choice is a label and a description".to_string()),
    };
    Ok(Asked {
        header: get(value, "header")?,
        text: get(value, "text")?,
        choices: choices.into_iter().map(pair).collect::<Result<_, _>>()?,
        multi: value.get("multi") == Some(&Value::Bool(true)),
    })
}

fn ask(ctx: &ToolCtx, params: &Value) -> Answer {
    let listed: Vec<Value> = get(params, "questions").map_err(Fault::from)?;
    if listed.is_empty() || listed.len() > MOST_QUESTIONS {
        return Err(Fault::from(format!(
            "front.ask takes 1 to {MOST_QUESTIONS} questions"
        )));
    }
    let owned: Vec<Asked> = listed.iter().map(asked).collect::<Result<_, _>>()?;
    let questions: Vec<Question> = owned
        .iter()
        .map(|each| Question {
            header: &each.header,
            text: &each.text,
            choices: &each.choices,
            multi: each.multi,
        })
        .collect();
    let picked = ctx.front.ask(&questions);
    let each =
        |answers: Vec<String>| Value::Array(answers.into_iter().map(Value::String).collect());
    Ok(picked.map_or(Value::Null, |picked| {
        Value::Array(picked.into_iter().map(each).collect())
    }))
}

pub fn answer(ctx: &ToolCtx, method: &str, params: &Value) -> Answer {
    match method {
        "files.read" => {
            let path = path(ctx, params, "path")?;
            Ok(Value::String(ctx.files.read(&path).map_err(Fault::from)?))
        }
        "files.exists" => Ok(Value::Bool(ctx.files.exists(&path(ctx, params, "path")?))),
        "files.list" => listed(ctx, &path(ctx, params, "folder")?),
        "front.ask" => ask(ctx, params),
        "front.attended" => Ok(Value::Bool(ctx.front.attended())),
        "clock.now_ms" => Ok(Value::Number(ctx.clock.now_ms() as f64)),
        "random.uuid" => Ok(Value::String(ctx.random.uuid())),
        other => Err(Fault::from(format!(
            "the program lends no {other} to a plugin's tool or hook; it lends {}",
            LENT.join(", ")
        ))),
    }
}

#[cfg(test)]
mod tests;
