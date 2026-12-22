use super::{Always, relayed_path, remember_relayed, scope};
use json::Value;
use sdk::Attempt;
use sdk::ports::Files;
use testkit::Memory;

fn args(command: &str) -> Value {
    Value::Object(vec![(
        "command".to_string(),
        Value::String(command.to_string()),
    )])
}

fn attempt<'a>(files: &'a Memory, tool: &'a str, args: &'a Value) -> Attempt<'a> {
    Attempt {
        tool,
        args,
        read_only: false,
        edits: false,
        paths: &[],
        root: "/work",
        files,
        skill: None,
    }
}

fn held(always: &Always, files: &Memory, command: &str) -> bool {
    always.holds(&attempt(files, "Bash", &args(command)))
}

fn allowed_always(always: &Always, files: &Memory, command: &str) {
    always.asked(&attempt(files, "Bash", &args(command)));
    always.remember("Bash");
}

#[test]
fn always_allow_given_for_one_command_never_covers_another_program() {
    let files = Memory::default();
    let always = Always::default();
    allowed_always(&always, &files, "ls");
    assert!(held(&always, &files, "ls"));
    for other in [
        "git push --force",
        "rm -rf /",
        "ls -la",
        "ls; rm -rf /",
        "ls $(rm x)",
    ] {
        assert!(!held(&always, &files, other), "{other}");
    }
    assert!(!always.holds(&attempt(&files, "Write", &Value::Null)));
}

#[test]
fn a_command_is_remembered_by_its_program_and_subcommand_or_whole() {
    let none = Value::Null;
    assert_eq!(scope("Write", &none).as_deref(), Some("Write"));
    let of = |command: &str| scope("Bash", &args(command));
    assert_eq!(
        of("git status --short").as_deref(),
        Some("Bash(git status:*)")
    );
    assert_eq!(of("gh pr view 12").as_deref(), Some("Bash(gh pr view:*)"));
    assert_eq!(
        of("cargo test -p ui").as_deref(),
        Some("Bash(cargo test:*)")
    );
    assert_eq!(of("make test").as_deref(), Some("Bash(make test)"));
    assert_eq!(of("rm -rf build").as_deref(), Some("Bash(rm -rf build)"));
    assert_eq!(
        of("git -C sub status").as_deref(),
        Some("Bash(git -C sub status)")
    );
    for unscoped in [
        "sh -c 'rm x'",
        "sudo rm x",
        "xargs rm",
        "make test && make deploy",
        "echo $(date)",
        "rm 'a b'",
        "ls *",
        "ls '*'",
        "ls x:*",
        "",
    ] {
        assert_eq!(of(unscoped), None, "{unscoped}");
    }
    assert_eq!(scope("Bash", &none), None);
}

#[test]
fn a_remembered_family_covers_its_other_arguments_and_nothing_chained_to_it() {
    let files = Memory::default();
    let always = Always::default();
    allowed_always(&always, &files, "git status");
    assert!(held(&always, &files, "git status --short"));
    assert!(!held(&always, &files, "git push"));
    assert!(!held(&always, &files, "git status && git push"));
    allowed_always(&always, &files, "make test");
    assert!(held(&always, &files, "make test"));
    assert!(!held(&always, &files, "make test deploy"));
}

#[test]
fn a_tracker_write_a_monitor_a_slash_command_and_a_tool_that_was_not_the_one_asked_are_never_remembered()
 {
    let files = Memory::default();
    let always = Always::default();
    let none = Value::Null;
    for tool in [
        "ConnectorPost",
        "ConnectorCall",
        "Monitor",
        "RunSlashCommand",
    ] {
        always.asked(&attempt(&files, tool, &none));
        always.remember(tool);
        assert!(!always.holds(&attempt(&files, tool, &none)), "{tool}");
    }
    always.asked(&attempt(&files, "Write", &none));
    always.remember("Edit");
    assert!(!always.holds(&attempt(&files, "Edit", &none)));
    assert!(!always.holds(&attempt(&files, "Write", &none)));
    always.remember("Write");
    assert!(always.holds(&attempt(&files, "Write", &none)));
    always.remember("Write");
    always.clear();
    always.remember("Write");
    assert!(!always.holds(&attempt(&files, "Write", &none)));
}

#[test]
fn clearing_and_a_change_of_mode_forget_what_was_always_allowed() {
    let files = Memory::default();
    let always = Always::default();
    allowed_always(&always, &files, "git status");
    always.within(0);
    always.within(0);
    assert!(held(&always, &files, "git status"));
    always.within(1);
    assert!(!held(&always, &files, "git status"));
    allowed_always(&always, &files, "git status");
    always.clear();
    assert!(!held(&always, &files, "git status"));
}

#[test]
fn a_background_agent_holds_what_its_parent_always_allowed_for_the_command_it_asked() {
    let files = Memory::default();
    let path = relayed_path("/home", "builder-4-x");
    assert_eq!(path, "/home/agents/always/builder-4-x.json");
    let always = Always::default();
    always.relay(path.clone());
    assert!(!held(&always, &files, "git status"));
    always.asked(&attempt(&files, "Bash", &args("git status")));
    remember_relayed(&files, &path, "Bash").unwrap();
    remember_relayed(&files, &path, "Bash").unwrap();
    assert_eq!(files.read(&path).unwrap(), r#"["Bash"]"#);
    assert!(!held(&always, &files, "git push"));
    assert_eq!(files.read(&path).unwrap(), "[]");
    assert!(held(&always, &files, "git status -s"));
}

#[test]
fn always_allow_never_covers_the_same_command_fed_from_somewhere_else() {
    let files = Memory::default();
    for (command, family) in [
        ("psql", false),
        ("npm install", false),
        ("git commit -m x", true),
    ] {
        let always = Always::default();
        allowed_always(&always, &files, command);
        assert!(held(&always, &files, command));
        assert_eq!(held(&always, &files, &format!("{command} -v")), family);
        for fed in [
            "< evil",
            "<evil",
            "0< evil",
            "3<evil",
            "<&3",
            "<> evil",
            "<<EOF\nx\nEOF",
            "<<-EOF\nx\nEOF",
            "<<< evil",
            "<(evil)",
            "< <(evil)",
            "< $(evil)",
            "< 'e vil'",
        ] {
            let fed = format!("{command} {fed}");
            assert!(!held(&always, &files, &fed), "{fed}");
            assert_eq!(scope("Bash", &args(&fed)), None, "{fed}");
        }
        assert!(!held(&always, &files, &format!("<evil {command}")));
    }
}

#[test]
fn always_allow_tells_a_literal_word_from_one_the_shell_expands() {
    let files = Memory::default();
    let forms = [
        "touch 'a*'",
        "touch a*",
        "touch 'a*' 'b?'",
        "touch 'a*' b?",
        "touch a* 'b?'",
        "touch a'*'c*",
        "touch a*c'*'",
        "touch 'a[b]'",
        "touch a[b]",
    ];
    for allowed in forms {
        let always = Always::default();
        allowed_always(&always, &files, allowed);
        for other in forms {
            assert_eq!(
                held(&always, &files, other),
                allowed == other,
                "{allowed} then {other}"
            );
        }
    }
    let always = Always::default();
    allowed_always(&always, &files, "touch 'a*'");
    for same in ["touch \"a*\"", "touch a\\*", "touch  a'*'"] {
        assert!(held(&always, &files, same), "{same}");
    }
}

#[test]
fn an_allowed_family_still_covers_every_argument_but_not_an_expanded_subcommand() {
    let files = Memory::default();
    let always = Always::default();
    allowed_always(&always, &files, "git add a.rs");
    assert!(held(&always, &files, "git add src/*"));
    assert!(held(&always, &files, "git add 'src/*'"));
    let always = Always::default();
    allowed_always(&always, &files, "git 'ad*' a.rs");
    assert!(held(&always, &files, "git 'ad*' b*"));
    assert!(!held(&always, &files, "git ad* a.rs"));
}
