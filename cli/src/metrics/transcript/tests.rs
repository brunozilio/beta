use super::{Commit, Seen, committed, pull};
use sdk::{Block, Message, Role};

fn person(text: &str) -> Message {
    Message {
        role: Role::User,
        blocks: vec![Block::Text(text.to_string())],
    }
}

fn calls(uses: &[(&str, &str, &str)]) -> Message {
    let block = |(id, name, input): &(&str, &str, &str)| Block::ToolUse {
        id: id.to_string(),
        name: name.to_string(),
        input: json::parse(input).unwrap(),
    };
    Message {
        role: Role::Assistant,
        blocks: uses.iter().map(block).collect(),
    }
}

fn results(answers: &[(&str, &str, bool)]) -> Message {
    let block = |(id, content, is_error): &(&str, &str, bool)| Block::ToolResult {
        id: id.to_string(),
        content: content.to_string(),
        is_error: *is_error,
        images: None,
    };
    Message {
        role: Role::User,
        blocks: answers.iter().map(block).collect(),
    }
}

fn answer(text: &str) -> Message {
    Message {
        role: Role::Assistant,
        blocks: vec![Block::Text(text.to_string())],
    }
}

#[test]
fn turns_steps_tools_and_failures_are_counted_apart_from_denials() {
    let seen = Seen::read(&[
        person("fix the build"),
        calls(&[
            ("1", "Bash", r#"{"command":"cargo build"}"#),
            ("2", "Edit", r#"{"file_path":"src/main.rs"}"#),
            ("3", "Bash", r#"{"command":"rm -rf /"}"#),
        ]),
        results(&[
            ("1", "error[E0425]", true),
            ("2", "edited", false),
            ("3", "blocked by the secrets guardrail: no", true),
        ]),
        answer("done"),
        person("thanks"),
        answer("you're welcome"),
    ]);
    assert_eq!((seen.turns, seen.steps, seen.calls), (2, 3, 3));
    assert_eq!(seen.errors, 1);
    assert_eq!(seen.blocked, vec![("secrets".to_string(), 1)]);
    assert_eq!(seen.tools[0], ("Bash".to_string(), 2));
    assert_eq!(seen.intervened, 0);
}

#[test]
fn a_turn_where_the_person_was_asked_declined_or_cancelled_counts_as_an_intervention() {
    let seen = Seen::read(&[
        person("deploy"),
        calls(&[("1", "AskUserQuestion", r#"{"question":"which env?"}"#)]),
        results(&[("1", "staging", false)]),
        person("again"),
        calls(&[("2", "Bash", r#"{"command":"deploy"}"#)]),
        results(&[("2", "the person declined this call; ask", true)]),
        person("quiet one"),
        answer("ok"),
    ]);
    assert_eq!((seen.turns, seen.intervened), (3, 2));
    assert_eq!((seen.asked, seen.declined, seen.errors), (1, 1, 0));
}

#[test]
fn memory_reads_and_writes_are_the_file_calls_inside_the_memory_folder() {
    let seen = Seen::read(&[
        person("remember"),
        calls(&[
            (
                "1",
                "Read",
                r#"{"file_path":"/w/.agents/memory/MEMORY.md"}"#,
            ),
            ("2", "Write", r#"{"file_path":".agents/memory/user.md"}"#),
            ("3", "Edit", r#"{"file_path":"/w/src/memory/mod.rs"}"#),
        ]),
    ]);
    assert_eq!((seen.memory_reads, seen.memory_writes), (1, 1));
}

#[test]
fn commits_and_pull_requests_the_agent_made_are_found_in_its_commands() {
    let seen = Seen::read(&[
        person("ship"),
        calls(&[
            (
                "1",
                "Bash",
                r#"{"command":"git commit -m x","folder":"/w/repo"}"#,
            ),
            ("2", "Bash", r#"{"command":"gh pr create --fill"}"#),
        ]),
        results(&[
            ("1", "[feat/x 1a2b3c4] add x\n 1 file changed", false),
            (
                "2",
                "Creating pull request\nhttps://github.com/o/r/pull/12\n",
                false,
            ),
        ]),
    ]);
    let commit = Commit {
        folder: "/w/repo".to_string(),
        sha: "1a2b3c4".to_string(),
    };
    assert_eq!(seen.commits, vec![commit]);
    assert_eq!(seen.pulls, vec!["https://github.com/o/r/pull/12"]);
}

#[test]
fn only_the_shapes_git_and_gh_print_are_taken() {
    assert_eq!(
        committed("[main (root-commit) abcdef1] first").as_deref(),
        Some("abcdef1")
    );
    assert_eq!(committed("[x] not a commit"), None);
    assert_eq!(committed("[main zzzzzzz] no hex"), None);
    assert_eq!(
        pull("(https://github.com/o/r/pull/7).").as_deref(),
        Some("https://github.com/o/r/pull/7")
    );
    assert_eq!(pull("https://github.com/o/r/pulls"), None);
    assert_eq!(pull("http://github.com/o/r/pull/7"), None);
}

#[test]
fn skills_are_counted_by_name_when_they_load() {
    let seen = Seen::read(&[
        person("ship it"),
        calls(&[
            ("1", "Skill", r#"{"skill":"commit"}"#),
            ("2", "Skill", r#"{"skill":"commit"}"#),
            ("3", "Skill", r#"{"skill":"missing"}"#),
        ]),
        results(&[
            ("1", "loaded", false),
            ("2", "loaded", false),
            ("3", "no such skill", true),
        ]),
    ]);
    assert_eq!(seen.skills, vec![("commit".to_string(), 2)]);
}
