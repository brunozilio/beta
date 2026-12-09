use json::Value;
use sdk::ToolCtx;

pub fn resolve(root: &str, path: &str) -> String {
    if path.starts_with('/') {
        return path.to_string();
    }
    let path = path.strip_prefix("./").unwrap_or(path);
    if path.is_empty() || path == "." {
        return root.to_string();
    }
    format!("{}/{path}", root.trim_end_matches('/'))
}

pub fn filled<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    let value = sdk::tool::text(args, key)?;
    if value.trim().is_empty() {
        return Err(format!("{key} is empty; pass a non-empty string"));
    }
    Ok(value)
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
mod tests {
    use super::*;
    use json::parse;

    #[test]
    fn relative_paths_join_the_root_and_absolute_ones_stay() {
        assert_eq!(resolve("/work", "src/a.rs"), "/work/src/a.rs");
        assert_eq!(resolve("/work/", "./a.rs"), "/work/a.rs");
        assert_eq!(resolve("/work", "."), "/work");
        assert_eq!(resolve("/work", "/etc/hosts"), "/etc/hosts");
    }

    #[test]
    fn empty_text_is_refused_with_what_to_pass() {
        let args = parse(r#"{"path":"  "}"#).unwrap();
        assert_eq!(
            filled(&args, "path"),
            Err("path is empty; pass a non-empty string".to_string())
        );
    }

    #[test]
    fn counts_must_be_whole_and_not_negative() {
        let args = parse(r#"{"a":3,"b":-1,"c":1.5}"#).unwrap();
        assert_eq!(count(&args, "a"), Ok(Some(3)));
        assert_eq!(count(&args, "z"), Ok(None));
        assert!(count(&args, "b").is_err());
        assert!(count(&args, "c").is_err());
    }

    #[test]
    fn flags_default_to_false() {
        let args = parse(r#"{"on":true}"#).unwrap();
        assert!(flag(&args, "on"));
        assert!(!flag(&args, "off"));
    }
}
