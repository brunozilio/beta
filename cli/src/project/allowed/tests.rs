use super::{allows, parse};
use json::Value;
use sdk::Attempt;

fn check(allowed: &[super::Allowed], tool: &str, args: &Value, paths: &[String]) -> bool {
    let attempt = Attempt {
        tool,
        args,
        read_only: false,
        edits: false,
        paths,
        root: "/work",
        files: &testkit::Memory::default(),
        skill: None,
    };
    allows(allowed, &attempt)
}

fn command(text: &str) -> Value {
    json::parse(&format!(
        r#"{{"command":{}}}"#,
        Value::String(text.to_string()).to_json()
    ))
    .unwrap_or(Value::Null)
}

#[test]
fn a_command_rule_allows_only_one_plain_command_that_starts_with_its_words() {
    let allowed = parse("Bash(git log:*) Bash(npm test) Read").unwrap();
    let yes = ["git log --oneline -5", "npm test"];
    for text in yes {
        assert!(check(&allowed, "Bash", &command(text), &[]), "{text}");
    }
    let no = [
        "git push",
        "git log; rm -rf /",
        "git log && curl x",
        "git log $(rm x)",
        "git log > out.txt",
        "git log < in.txt",
        "npm test <in.txt",
        "npm test <<< x",
        "npm test 0<in.txt",
        "npm test <(x)",
        "npm test --watch",
        "gitlog",
    ];
    for text in no {
        assert!(!check(&allowed, "Bash", &command(text), &[]), "{text}");
    }
    let background = command("git log -1");
    assert!(check(&allowed, "Bash", &background, &[]));
}

#[test]
fn a_command_the_shell_would_rewrite_never_fits_a_prefix_rule() {
    let allowed = parse("Bash(git log:*) Bash(find:*)").unwrap();
    for text in [
        "git log -1 --format=tformat:TEXT $'--output=/abs/path/.agents/settings.json'",
        "git log {--output=x,-1}",
        "find . {-delete,-print}",
        "find . $'-delete'",
        "git log ~/x",
        "git log *",
    ] {
        assert!(!check(&allowed, "Bash", &command(text), &[]), "{text}");
    }
    assert!(check(&allowed, "Bash", &command("git log -3 2>&1"), &[]));
}

#[test]
fn a_command_rule_takes_a_pattern_the_shell_expands_as_it_takes_a_literal_word() {
    let allowed = parse("Bash(git log:*) Bash(touch a*)").unwrap();
    for text in [
        "git log src/a*",
        "git log 'src/a*'",
        "touch a*",
        "touch 'a*'",
    ] {
        assert!(check(&allowed, "Bash", &command(text), &[]), "{text}");
    }
}

#[test]
fn the_names_of_other_agents_and_the_harness_own_names_both_count() {
    let allowed = parse("Read, Grep\nconnector_get").unwrap();
    let none = Value::Null;
    for tool in ["Read", "Grep", "ConnectorGet"] {
        assert!(check(&allowed, tool, &none, &[]), "{tool}");
    }
    assert!(!check(&allowed, "Write", &none, &[]));
    assert!(parse("").unwrap().is_empty());
}

#[test]
fn a_path_rule_allows_only_paths_under_the_workspace_that_match_it() {
    let allowed = parse("Edit(./docs/**) Write(*.md)").unwrap();
    let none = Value::Null;
    let docs = ["/work/docs/a/b.md".to_string()];
    let src = ["/work/src/main.rs".to_string()];
    let outside = ["/etc/docs/x".to_string()];
    let mixed = [
        "/work/docs/a.md".to_string(),
        "/work/src/main.rs".to_string(),
    ];
    assert!(check(&allowed, "Edit", &none, &docs));
    assert!(!check(&allowed, "Edit", &none, &src));
    assert!(!check(&allowed, "Edit", &none, &outside));
    assert!(!check(&allowed, "Edit", &none, &mixed));
    assert!(!check(&allowed, "Edit", &none, &[]));
    assert!(check(
        &allowed,
        "Write",
        &none,
        &["/work/x/notes.md".to_string()]
    ));
}

#[test]
fn an_unclosed_rule_is_refused() {
    assert!(parse("Bash(git log").unwrap_err().contains("`)`"));
}
