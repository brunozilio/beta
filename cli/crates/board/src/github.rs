use crate::machine::Programs;
use crate::merging::METHODS;
use crate::value::{cut, figure, list, object, string, text};
use json::Value;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

static LOOKING: Mutex<()> = Mutex::new(());

const SHOWN: &str = "url,number,state,additions,deletions,changedFiles,statusCheckRollup,latestReviews,mergeCommit,mergeable,mergeStateStatus,headRefOid,baseRefName";
const OPINIONS: &str = "query=query($url: URI!) { resource(url: $url) { ... on PullRequest { latestOpinionatedReviews(first: 100) { pageInfo { hasNextPage } nodes { state } } } } }";
const CONTENT: [&str; 2] = ["APPROVED", "DISMISSED"];
const METHOD: &str = "viewerDefaultMergeMethod";
const PASSED: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];
const REVIEWS: usize = 20;
const CHECKS: usize = 30;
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
    (path, base, branch): (&Path, &str, &str),
    (title, body): (&str, &str),
) -> Result<Value, String> {
    let target = base.strip_prefix("origin/").unwrap_or(base);
    let asked = [
        "gh",
        "pr",
        "create",
        "--base",
        target,
        "--head",
        branch,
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
    view(programs, path, branch).ok_or_else(|| {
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
    if any(&WAITING) {
        return "pending";
    }
    let passed = passed_of(rollup) == rollup.len() as u64;
    if passed { "passing" } else { "" }
}

pub fn passed_of(rollup: &[Value]) -> u64 {
    let passed = rollup
        .iter()
        .filter(|each| PASSED.contains(&state(each).as_str()));
    passed.count() as u64
}

pub fn ran_of(rollup: &[Value]) -> u64 {
    let ran = rollup.iter().filter(|each| state(each) == PASSED[0]);
    ran.count() as u64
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

fn refused(found: &[Value]) -> bool {
    let refuses = |each: &Value| text(each, "state") == "CHANGES_REQUESTED";
    found.iter().any(refuses)
}

pub fn merged_at(found: &Value) -> String {
    let oid = found
        .get("mergeCommit")
        .map_or("", |commit| text(commit, "oid"));
    hex(oid)
}

fn hex(oid: &str) -> String {
    let hex = oid.len() <= 64 && oid.chars().all(|each| each.is_ascii_hexdigit());
    if hex { oid.to_string() } else { String::new() }
}

fn named(found: &Value, name: &str) -> String {
    let word = text(found, name);
    let plain = word.len() <= 40 && word.chars().all(|c| c.is_ascii_uppercase() || c == '_');
    if plain {
        word.to_string()
    } else {
        String::new()
    }
}

fn first<'a>(each: &'a Value, names: [&str; 2]) -> &'a str {
    let found = names.map(|name| text(each, name));
    found
        .into_iter()
        .find(|word| !word.is_empty())
        .unwrap_or("")
}

pub fn listed(rollup: &[Value]) -> Value {
    let read = |each: &Value| {
        let state = state(each);
        let state = match state.as_str() {
            state if FAILED.contains(&state) => "failed",
            state if WAITING.contains(&state) => "running",
            state if PASSED.contains(&state) => "passed",
            _ => "unknown",
        };
        let name = first(each, ["name", "context"]);
        let link = first(each, ["detailsUrl", "targetUrl"]);
        let plain = |c: char| !c.is_whitespace() && !c.is_control();
        let link =
            match link.starts_with("https://") && link.len() <= 500 && link.chars().all(plain) {
                true => link,
                false => "",
            };
        let name: String = name.chars().filter(|c| !c.is_control()).collect();
        let fields = vec![
            ("name", string(cut(&name, 100))),
            ("state", string(state)),
            ("link", string(link)),
        ];
        object(fields)
    };
    let mut all: Vec<Value> = rollup.iter().map(read).collect();
    all.sort_by_key(|each| match text(each, "state") {
        "failed" => 0,
        "running" => 1,
        _ => 2,
    });
    all.truncate(CHECKS);
    Value::Array(all)
}

pub fn view(programs: &Programs, path: &Path, which: &str) -> Option<Value> {
    let asked = ["gh", "pr", "view", which, "--json", SHOWN];
    let ran = {
        let _alone = LOOKING.lock().unwrap_or_else(PoisonError::into_inner);
        programs.run(&asked, path)
    };
    let found = json::parse(&ran.out).ok().filter(|_| ran.ok)?;
    let kept = |name: &str| found.get(name).cloned().unwrap_or(Value::Null);
    let rollup = list(&found, "statusCheckRollup");
    let reviews = list(&found, "latestReviews");
    Some(object(vec![
        ("url", kept("url")),
        ("number", kept("number")),
        ("state", kept("state")),
        ("additions", kept("additions")),
        ("deletions", kept("deletions")),
        ("files", kept("changedFiles")),
        ("checks", string(checks_of(rollup))),
        ("checksPassed", figure(passed_of(rollup))),
        ("checksRan", figure(ran_of(rollup))),
        ("checksTotal", figure(rollup.len() as u64)),
        ("reviews", reviews_of(reviews)),
        ("refused", Value::Bool(refused(reviews))),
        ("commit", string(merged_at(&found))),
        ("mergeable", string(named(&found, "mergeable"))),
        ("mergeState", string(named(&found, "mergeStateStatus"))),
        ("checkList", listed(rollup)),
        ("head", string(hex(text(&found, "headRefOid")))),
        ("base", string(text(&found, "baseRefName"))),
    ]))
}

fn opinions(programs: &Programs, path: &Path, url: &str) -> Option<Value> {
    let host = url.strip_prefix("https://")?.split('/').next()?;
    let about = format!("url={url}");
    let mut asked = vec!["gh", "api", "graphql", "--hostname", host];
    asked.extend(["-f", OPINIONS, "-f", &about]);
    let ran = programs.run(&asked, path);
    let found = json::parse(&ran.out).ok().filter(|_| ran.ok)?;
    let whole = found.get("errors").is_none();
    let resource = found.get("data")?.get("resource")?;
    let reviews = resource.get("latestOpinionatedReviews")?;
    whole.then(|| reviews.clone())
}

pub fn unopposed(programs: &Programs, path: &Path, url: &str) -> bool {
    let Some(reviews) = opinions(programs, path, url) else {
        return false;
    };
    let more = reviews
        .get("pageInfo")
        .and_then(|page| page.get("hasNextPage"));
    let Some(Value::Array(all)) = reviews.get("nodes") else {
        return false;
    };
    let content = |each: &Value| CONTENT.contains(&text(each, "state"));
    more == Some(&Value::Bool(false)) && all.iter().all(content)
}

pub fn usual_method(programs: &Programs, path: &Path) -> Option<&'static str> {
    let asked = ["gh", "repo", "view", "--json", METHOD];
    let ran = programs.run(&asked, path);
    let found = json::parse(&ran.out).ok().filter(|_| ran.ok)?;
    let usual = text(&found, METHOD).to_lowercase();
    METHODS.into_iter().find(|method| *method == usual)
}

#[cfg(test)]
mod tests;
