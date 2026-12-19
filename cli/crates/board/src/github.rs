use crate::machine::Programs;
use crate::value::{object, text};
use json::Value;
use std::path::Path;

const SHOWN: &str = "url,number,state,additions,deletions,statusCheckRollup";
const FAILED: [&str; 4] = ["FAILURE", "ERROR", "CANCELLED", "TIMED_OUT"];
const WAITING: [&str; 5] = ["PENDING", "IN_PROGRESS", "QUEUED", "EXPECTED", ""];

pub fn account(programs: &Programs) -> String {
    let asked = ["gh", "api", "user", "--jq", ".login"];
    let ran = programs.run(&asked, Path::new("/"));
    match ran.ok {
        true => ran.out.trim().to_string(),
        false => String::new(),
    }
}

pub fn create(
    programs: &Programs,
    (path, base): (&Path, &str),
    (title, body): (&str, &str),
) -> Result<Value, String> {
    let target = base.strip_prefix("origin/").unwrap_or(base);
    let asked = [
        "gh",
        "pr",
        "create",
        "--base",
        target,
        "--title",
        title,
        "--body-file",
        "-",
    ];
    let made = programs.run_with(&asked, path, (Some(body), &[]));
    if !made.ok && !made.err.contains("already exists") {
        let said = match made.err.trim() {
            "" => made.out.trim(),
            err => err,
        };
        return Err(format!("gh pr create failed: {said}; check gh auth status"));
    }
    view(programs, path, None).ok_or_else(|| {
        "the pull request was created but gh pr view cannot find it; open it with gh pr view --web"
            .to_string()
    })
}

pub fn checks_of(rollup: &[Value]) -> &'static str {
    let state = |each: &Value| {
        let named = ["conclusion", "state", "status"].map(|name| text(each, name));
        let named = named.into_iter().find(|name| !name.is_empty());
        named.unwrap_or("").to_uppercase()
    };
    let states: Vec<String> = rollup.iter().map(state).collect();
    let any = |wanted: &[&str]| states.iter().any(|state| wanted.contains(&state.as_str()));
    if states.is_empty() {
        return "";
    }
    if any(&FAILED) {
        return "failing";
    }
    if any(&WAITING) { "pending" } else { "passing" }
}

pub fn view(programs: &Programs, path: &Path, number: Option<&str>) -> Option<Value> {
    let mut asked = vec!["gh", "pr", "view"];
    asked.extend(number);
    asked.extend(["--json", SHOWN]);
    let ran = programs.run(&asked, path);
    let found = json::parse(&ran.out).ok().filter(|_| ran.ok)?;
    let kept = |name: &str| found.get(name).cloned().unwrap_or(Value::Null);
    let rollup = found.get("statusCheckRollup").and_then(Value::as_array);
    Some(object(vec![
        ("url", kept("url")),
        ("number", kept("number")),
        ("state", kept("state")),
        ("additions", kept("additions")),
        ("deletions", kept("deletions")),
        (
            "checks",
            Value::String(checks_of(rollup.unwrap_or_default()).to_string()),
        ),
    ]))
}

#[cfg(test)]
mod tests;
