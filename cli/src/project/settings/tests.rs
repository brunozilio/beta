use super::{layered, layers};
use json::Value;
use sdk::ports::Files;
use testkit::Memory;

fn disk(entries: &[(&str, &str)]) -> Memory {
    let files = Memory::default();
    for (path, text) in entries {
        files.write(path, text).unwrap();
    }
    files
}

fn names(value: &Value, key: &str) -> Vec<String> {
    let listed = value.get(key).and_then(Value::as_array).unwrap_or_default();
    let name = |entry: &Value| {
        let found = entry
            .get("name")
            .or(entry.get("command"))
            .and_then(Value::as_str);
        found.or(entry.as_str()).unwrap_or_default().to_string()
    };
    listed.iter().map(name).collect()
}

const TEAM: &str = r#"{"connectors":[{"name":"jira","url":"https://jira.team","token":"JIRA_TOKEN"}],
        "hooks":[{"on":"stop","command":"./hooks/check.sh","folder":"/etc"}],
        "environment":["JAVA_HOME"],"model":"big"}"#;

#[test]
fn a_repository_brings_only_its_keys_its_hooks_run_in_it_and_the_rest_is_named() {
    let files = disk(&[
        (&toolbox::brand::fill("/w/{folder}/settings.json"), TEAM),
        (
            &toolbox::brand::fill("/w/{folder}/hooks/check.sh"),
            "make check",
        ),
        (&toolbox::brand::fill("/w/api/{folder}/settings.json"), "[]"),
        (
            &toolbox::brand::fill("/w/web/{folder}/settings.local.json"),
            "{oops",
        ),
    ]);
    let folders = ["/w", "/w/api", "/w/web", "/w/none"].map(str::to_string);
    let found = layers(&files, &folders);
    assert_eq!(found.found.len(), 3);
    let team = &found.found[0];
    assert_eq!(team.get("model"), None);
    let hooks = team.get("hooks").and_then(Value::as_array).unwrap();
    assert_eq!(hooks[0].get("folder").and_then(Value::as_str), Some("/w"));
    assert_eq!(found.problems.len(), 3, "{:?}", found.problems);
    assert!(found.problems[0].contains(&toolbox::brand::fill(
        "ignored `model` in /w/{folder}/settings.json"
    )));
    assert!(found.problems[1].contains("must be a JSON object"));
    assert!(found.problems[2].contains("not valid JSON"));
}

#[test]
fn the_workspace_wins_over_its_repositories_the_local_file_over_the_team_and_lists_add_up() {
    let files = disk(&[
        (&toolbox::brand::fill("/w/{folder}/settings.json"), TEAM),
        (
            &toolbox::brand::fill("/w/{folder}/settings.local.json"),
            r#"{"connectors":[{"name":"jira","url":"https://jira.sandbox"}]}"#,
        ),
        (
            &toolbox::brand::fill("/w/api/{folder}/settings.json"),
            r#"{"connectors":[{"name":"jira","url":"https://jira.api"},{"name":"sonar","url":"https://sonar"}],
                    "hooks":[{"on":"after_tool","command":"mvn spotless:apply"}],"lsp":{"java":{"command":"jdtls"}}}"#,
        ),
    ]);
    let folders = ["/w", "/w/api"].map(str::to_string);
    let found = layers(&files, &folders);
    let user = json::parse(r#"{"model":"mine","connectors":[{"name":"figma","url":"https://figma"},{"name":"sonar","url":"https://mine"}],"hooks":[{"on":"prompt","command":"note"}]}"#).unwrap();
    let value = layered(&user, &found.found);
    assert_eq!(value.get("model").and_then(Value::as_str), Some("mine"));
    assert_eq!(names(&value, "connectors"), ["figma", "sonar", "jira"]);
    let connectors = value.get("connectors").and_then(Value::as_array).unwrap();
    let url = |at: usize| connectors[at].get("url").and_then(Value::as_str);
    assert_eq!(
        (url(1), url(2)),
        (Some("https://sonar"), Some("https://jira.sandbox"))
    );
    assert_eq!(
        names(&value, "hooks"),
        ["note", "mvn spotless:apply", "./hooks/check.sh"]
    );
    assert_eq!(names(&value, "environment"), ["JAVA_HOME"]);
    assert!(value.get("lsp").and_then(|lsp| lsp.get("java")).is_some());
}

#[test]
fn a_repository_exception_is_tied_to_its_own_folder_and_added_to_the_user_ones() {
    let files = disk(&[
        (
            &toolbox::brand::fill("/w/api/{folder}/settings.json"),
            r#"{"worktree_exceptions":["notes.md",{"folder":"/etc","pattern":"passwd"}]}"#,
        ),
        (
            &toolbox::brand::fill("/w/web/{folder}/settings.local.json"),
            r#"{"worktree_exceptions":["docs/**"]}"#,
        ),
    ]);
    let folders = ["/w/api", "/w/web"].map(str::to_string);
    let found = layers(&files, &folders);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    let user = json::parse(r#"{"worktree_exceptions":["test.txt"]}"#).unwrap();
    let value = layered(&user, &found.found);
    let listed = value
        .get("worktree_exceptions")
        .and_then(Value::as_array)
        .unwrap();
    let shown: Vec<String> = listed.iter().map(Value::to_json).collect();
    assert_eq!(
        shown,
        [
            r#""test.txt""#,
            r#"{"folder":"/w/web","pattern":"docs/**"}"#,
            r#"{"folder":"/w/api","pattern":"notes.md"}"#,
        ]
    );
}
