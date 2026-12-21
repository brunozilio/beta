use crate::machine::Programs;
use crate::value::{cut, figure, list, object, string, text};
use json::Value;
use std::path::Path;

const SHOWN: &str =
    "url,number,state,additions,deletions,statusCheckRollup,latestReviews,mergeCommit";
const PASSED: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];
const REVIEWS: usize = 20;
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

fn state(each: &Value) -> String {
    let named = ["conclusion", "state", "status"].map(|name| text(each, name));
    let named = named.into_iter().find(|name| !name.is_empty());
    named.unwrap_or("").to_uppercase()
}

pub fn checks_of(rollup: &[Value]) -> &'static str {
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

pub fn passed_of(rollup: &[Value]) -> u64 {
    let passed = rollup
        .iter()
        .filter(|each| PASSED.contains(&state(each).as_str()));
    passed.count() as u64
}

pub fn reviews_of(found: &[Value]) -> Value {
    let review = |each: &Value| {
        let by = each
            .get("author")
            .map_or("", |author| text(author, "login"));
        let fields = vec![
            ("by", string(cut(by, 100))),
            ("state", string(cut(text(each, "state"), 40))),
        ];
        (!by.is_empty()).then(|| object(fields))
    };
    Value::Array(found.iter().filter_map(review).take(REVIEWS).collect())
}

pub fn merged_at(found: &Value) -> String {
    let oid = found
        .get("mergeCommit")
        .map_or("", |commit| text(commit, "oid"));
    let hex = oid.len() <= 64 && oid.chars().all(|each| each.is_ascii_hexdigit());
    if hex { oid.to_string() } else { String::new() }
}

pub fn view(programs: &Programs, path: &Path, number: Option<&str>) -> Option<Value> {
    let mut asked = vec!["gh", "pr", "view"];
    asked.extend(number);
    asked.extend(["--json", SHOWN]);
    let ran = programs.run(&asked, path);
    let found = json::parse(&ran.out).ok().filter(|_| ran.ok)?;
    let kept = |name: &str| found.get(name).cloned().unwrap_or(Value::Null);
    let rollup = list(&found, "statusCheckRollup");
    Some(object(vec![
        ("url", kept("url")),
        ("number", kept("number")),
        ("state", kept("state")),
        ("additions", kept("additions")),
        ("deletions", kept("deletions")),
        ("checks", string(checks_of(rollup))),
        ("checksPassed", figure(passed_of(rollup))),
        ("checksTotal", figure(rollup.len() as u64)),
        ("reviews", reviews_of(list(&found, "latestReviews"))),
        ("commit", string(merged_at(&found))),
    ]))
}

#[cfg(test)]
mod tests;
