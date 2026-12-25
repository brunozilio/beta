use json::Value;
use sdk::ToolCtx;

pub fn resolve(root: &str, path: &str) -> String {
    if path.starts_with('/') {
        return normal(path);
    }
    normal(&format!("{root}/{path}"))
}

fn normal(path: &str) -> String {
    let rooted = path.starts_with('/');
    let mut kept: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if kept.last().is_some_and(|last| *last != "..") => {
                kept.pop();
            }
            ".." if rooted => {}
            name => kept.push(name),
        }
    }
    match (rooted, kept.is_empty()) {
        (true, _) => format!("/{}", kept.join("/")),
        (false, true) => ".".to_string(),
        (false, false) => kept.join("/"),
    }
}

pub fn landing(ctx: &ToolCtx, path: &str) -> String {
    let asked = resolve(&ctx.real_root(), path);
    super::judged::place(&asked).unwrap_or_else(|| ctx.files.real(&asked))
}

pub fn filled<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    let value = sdk::tool::text(args, key)?;
    if value.trim().is_empty() {
        return Err(format!("{key} is empty; pass a non-empty string"));
    }
    Ok(value)
}

pub fn given<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    let value = args.get(key).and_then(Value::as_str);
    value.filter(|text| !text.trim().is_empty())
}

pub fn path(ctx: &ToolCtx, args: &Value, key: &str) -> Result<String, String> {
    Ok(resolve(ctx.root, filled(args, key)?))
}

pub fn count(args: &Value, key: &str) -> Result<Option<usize>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) if *n >= 0.0 && n.fract() == 0.0 => Ok(Some(*n as usize)),
        Some(_) => Err(format!("{key} must be a whole number, zero or more")),
    }
}

pub fn flag(args: &Value, key: &str) -> bool {
    matches!(args.get(key), Some(Value::Bool(true)))
}

pub fn raw_path(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(|path| vec![path.to_string()])
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
