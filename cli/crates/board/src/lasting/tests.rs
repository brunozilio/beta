use super::{action, scope, shown};
use crate::testing::parsed;
use json::Value;

fn asking(always: &str, command: &str) -> Value {
    asking_with(always, command, "")
}

fn asking_with(always: &str, command: &str, more: &str) -> Value {
    let command = Value::String(command.to_string()).to_json();
    parsed(&format!(
        r#"{{"ask":"permission","tool":"Bash","reason":null,"always":"{always}","input":{{"command":{command}{more}}}}}"#
    ))
}

#[test]
fn a_plain_command_lasts_with_the_very_scope_the_program_gave() {
    for (always, command, words) in [
        ("Bash(npm install)", "npm install", "npm install"),
        ("Bash(npm install)", "  npm  install ", "npm install"),
        ("Bash(make check)", "make check", "make check"),
        ("Bash(git add:*)", "git add src/a.ts", "git add *"),
        (
            "Bash(git commit:*)",
            r#"git commit -m "fix: tidy up""#,
            "git commit *",
        ),
        ("Bash(cargo test:*)", "cargo test -p board", "cargo test *"),
    ] {
        let ask = asking(always, command);
        assert_eq!(scope(&ask), Some(always), "{command}");
        assert_eq!(shown(always).as_deref(), Some(words));
    }
}

#[test]
fn a_chained_redirected_or_expanded_command_never_lasts_whatever_scope_it_claims() {
    for tail in [
        " && rm -rf /",
        "; rm -rf /",
        ";rm -rf /",
        " | sh",
        " || true",
        " &",
        " > out",
        " >out",
        " < in",
        " <<EOF\nrm\nEOF",
        " $(rm -rf /)",
        " `rm -rf /`",
        " $HOME",
        " ${IFS}rm",
        "\nrm -rf /",
        "\r\nrm -rf /",
        "\u{b}rm",
        "\tx",
        "\0",
        " \\\n rm",
        " {a,b}",
        " *",
        " ~/x",
        " # quiet",
        " !!",
        " <(rm)",
    ] {
        for (always, command) in [
            ("Bash(npm install)", "npm install"),
            ("Bash(git add:*)", "git add x"),
            ("Bash(cargo test:*)", "cargo test"),
        ] {
            let ask = asking(always, &format!("{command}{tail}"));
            assert_eq!(scope(&ask), None, "{command}{tail:?}");
        }
    }
}

#[test]
fn a_command_that_is_not_what_the_scope_says_never_lasts() {
    for (always, command) in [
        ("Bash(npm install)", "npm install left-pad"),
        ("Bash(npm install)", "npm installer"),
        ("Bash(npm install)", "npm"),
        ("Bash(npm install)", "X=1 npm install"),
        ("Bash(npm install)", "npm\u{a0}install"),
        ("Bash(npm install)", ""),
        ("Bash(git add:*)", "git addx"),
        ("Bash(git add:*)", "git -c core.pager=x add y"),
        ("Bash(cargo test:*)", "cargo test --config x"),
        ("Bash(cargo test:*)", "cargo test --config=runner=x"),
        ("Bash(cargo test:*)", r#"cargo test "--config" x"#),
        ("Bash(cargo test:*)", "cargo test --con''fig x"),
        ("Bash(cargo test:*)", "cargo test -Zunstable"),
    ] {
        assert_eq!(scope(&asking(always, command)), None, "{command}");
    }
}

#[test]
fn a_wide_or_weighty_scope_never_lasts() {
    for always in [
        "",
        "Bash",
        "Bash()",
        "Bash(:*)",
        "Bash( )",
        "Bash(*)",
        "Bash(npm:*)",
        "Bash(git push:*)",
        "Bash(git reset:*)",
        "Bash(git clean:*)",
        "Bash(git config:*)",
        "Bash(cargo run:*)",
        "Bash(cargo install:*)",
        "Bash(gh api repos/x:*)",
        "Bash(kubectl exec:*)",
        "Bash(rm -rf dist)",
        "Bash(/bin/rm x)",
        "Bash(npm run deploy:prod)",
        "Bash(npm publish)",
        "Bash(git -C x push)",
        "Bash(make x --force)",
        "Bash(terraform destroy)",
        "Bash(find . -delete)",
        "Bash(npm install; rm x)",
        "WebFetch",
        "Edit",
        "mcp__pay__refund",
    ] {
        assert_eq!(action(always), None, "{always}");
    }
    assert_eq!(action(&format!("Bash({})", "a".repeat(200))), None);
}

#[test]
fn a_question_with_a_reason_another_tool_or_an_unknown_argument_never_lasts() {
    let given = r#","description":"d","timeout":5,"run_in_background":false"#;
    let plain = asking_with("Bash(npm install)", "npm install", given);
    assert!(scope(&plain).is_some());
    for more in [
        r#","run_in_background":true"#,
        r#","run_in_background":"yes""#,
        r#","folder":"/etc""#,
        r#","sandbox":false"#,
    ] {
        let ask = asking_with("Bash(npm install)", "npm install", more);
        assert_eq!(scope(&ask), None, "{more}");
    }
    let changed = |name: &str, value: Value| {
        let mut ask = plain.clone();
        crate::value::set(&mut ask, name, value);
        scope(&ask).is_some()
    };
    let words = |text: &str| Value::String(text.to_string());
    assert!(!changed("reason", words("the sensitive guardrail asks: x")));
    assert!(!changed("reason", words("")));
    assert!(!changed("reason", Value::Bool(false)));
    assert!(!changed("ask", words("question")));
    assert!(!changed("tool", words("REPL")));
    assert!(!changed("always", Value::Null));
    assert!(!changed("input", Value::Null));
    assert!(!changed(
        "input",
        parsed(r#"{"command":["npm","install"]}"#)
    ));
}
