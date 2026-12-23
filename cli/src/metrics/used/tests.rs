use super::{Use, use_from, use_json};
use crate::metrics::{Ended, Helped, Metrics, Scope, Seen, Turn, gather, helped_json, turn_json};
use crate::store::{JsonFiles, fingerprint, kept};
use sdk::{Block, Message, Past, Role};
use testkit::{Memory, said};

const OLD: &str = "0001000-old";

fn past(tool: &str, args: &str, ok: bool) -> Past {
    Past {
        tool: tool.to_string(),
        args: args.to_string(),
        ok,
    }
}

fn recorded(store: &JsonFiles, tool: &str, at: i64) {
    let used = Use::of(&past(tool, "{}", true), at);
    store.spend(OLD, &use_json(&used)).unwrap();
}

fn called(id: &str, tool: &str) -> Message {
    let input = json::parse(r#"{"skill":"commit"}"#).unwrap();
    Message {
        role: Role::Assistant,
        blocks: vec![Block::ToolUse {
            id: id.to_string(),
            name: tool.to_string(),
            input,
        }],
    }
}

fn answered(id: &str) -> Message {
    Message {
        role: Role::User,
        blocks: vec![Block::ToolResult {
            id: id.to_string(),
            content: "done".to_string(),
            is_error: false,
            images: None,
        }],
    }
}

fn ended(store: &JsonFiles, at: i64) {
    let messages = store.load(OLD).unwrap();
    let turn = Turn {
        at,
        ended: Some(Ended {
            messages: messages.len() as u64,
            last: fingerprint(messages.last().unwrap()),
        }),
        ..Turn::default()
    };
    store.spend(OLD, &turn_json(&turn)).unwrap();
}

fn worked(store: &JsonFiles, id: &str, tool: &str) {
    let messages = [said("go"), called(id, tool), answered(id)];
    store.append(OLD, &messages).unwrap();
}

fn since(store: &JsonFiles, since: i64) -> Metrics {
    gather(store, &Scope { since, only: None })
}

fn named(names: &[(&str, u64)]) -> Vec<(String, u64)> {
    let named = |(name, count): &(&str, u64)| (name.to_string(), *count);
    names.iter().map(named).collect()
}

#[test]
fn a_use_is_read_back_as_written_and_names_a_skill_only_when_it_loaded() {
    let skill = r#"{"skill":"commit"}"#;
    let loaded = Use::of(&past("Skill", skill, true), 7);
    assert_eq!(loaded.skill.as_deref(), Some("commit"));
    assert_eq!(use_from(&use_json(&loaded)), Some(loaded));
    let refused = Use::of(&past("Skill", skill, false), 7);
    assert_eq!(refused.skill, None);
    assert_eq!(use_from(&use_json(&refused)), Some(refused));
    let other = json::parse(r#"{"record":"turn","at":7}"#).unwrap();
    assert_eq!(use_from(&other), None);
}

#[test]
fn the_calls_a_script_made_count_beside_the_script() {
    let files = Memory::default();
    let store = kept(&files, "/home");
    worked(&store, "t1", "REPL");
    for (tool, at) in [("RepoMap", 2_000), ("Grep", 2_001), ("Grep", 2_002)] {
        recorded(&store, tool, at);
    }
    recorded(&store, "REPL", 2_003);
    ended(&store, 2_004);
    let expected = named(&[("Grep", 2), ("REPL", 1), ("RepoMap", 1)]);
    assert_eq!(since(&store, 0).seen.tools, expected);
}

#[test]
fn a_compaction_takes_no_use_away() {
    let files = Memory::default();
    let store = kept(&files, "/home");
    worked(&store, "t1", "Skill");
    let used = Use::of(&past("Skill", r#"{"skill":"commit"}"#, true), 2_000);
    store.spend(OLD, &use_json(&used)).unwrap();
    ended(&store, 2_001);
    store.rewrite(OLD, &[said("a summary")]).unwrap();
    let seen = since(&store, 0).seen;
    assert_eq!(seen.tools, named(&[("Skill", 1)]));
    assert_eq!(seen.skills, named(&[("commit", 1)]));
}

#[test]
fn an_old_session_resumed_today_brings_only_the_uses_of_the_period() {
    let files = Memory::default();
    let store = kept(&files, "/home");
    worked(&store, "t1", "Skill");
    recorded(&store, "Skill", 2_000);
    ended(&store, 2_001);
    worked(&store, "t2", "Read");
    recorded(&store, "Read", 9_000);
    ended(&store, 9_001);
    let seen = since(&store, 5_000).seen;
    assert_eq!(seen.tools, named(&[("Read", 1)]));
    assert!(seen.skills.is_empty());
    let all = since(&store, 0).seen.tools;
    assert_eq!(all, named(&[("Read", 1), ("Skill", 1)]));
}

#[test]
fn a_session_from_before_the_records_counts_by_the_turn_each_use_was_in() {
    let files = Memory::default();
    let store = kept(&files, "/home");
    worked(&store, "t1", "Skill");
    ended(&store, 2_000);
    worked(&store, "t2", "Grep");
    ended(&store, 6_000);
    let all = named(&[("Grep", 1), ("Skill", 1)]);
    assert_eq!(since(&store, 0).seen.tools, all);
    assert_eq!(since(&store, 0).seen.skills, named(&[("commit", 1)]));
    let recent = since(&store, 5_000).seen;
    assert_eq!(recent.tools, named(&[("Grep", 1)]));
    assert!(recent.skills.is_empty());
    worked(&store, "t3", "Read");
    recorded(&store, "Read", 9_000);
    let both = named(&[("Grep", 1), ("Read", 1), ("Skill", 1)]);
    assert_eq!(since(&store, 0).seen.tools, both);
    ended(&store, 9_001);
    assert_eq!(since(&store, 0).seen.tools, both);
}

#[test]
fn an_old_session_with_no_dated_turn_counts_whole_from_when_it_began() {
    let files = Memory::default();
    let store = kept(&files, "/home");
    worked(&store, "t1", "Grep");
    let turn = Turn {
        at: 9_000,
        ..Turn::default()
    };
    store.spend(OLD, &turn_json(&turn)).unwrap();
    assert_eq!(since(&store, 0).seen.tools, named(&[("Grep", 1)]));
    let recent = since(&store, 5_000);
    assert_eq!((recent.sessions, recent.seen.tools.len()), (1, 0));
}

#[test]
fn a_helper_is_counted_once_whether_its_calls_were_recorded_or_not() {
    let files = Memory::default();
    let store = kept(&files, "/home");
    store.append(OLD, &[said("go")]).unwrap();
    let helped = |at| {
        let seen = Seen {
            calls: 1,
            tools: named(&[("Read", 1)]),
            ..Seen::default()
        };
        let agent = "explore".to_string();
        let helped = Helped { at, agent, seen };
        store.spend(OLD, &helped_json(&helped)).unwrap();
    };
    helped(2_000);
    recorded(&store, "Read", 3_000);
    helped(3_001);
    let metrics = since(&store, 0);
    assert_eq!(metrics.seen.tools, named(&[("Read", 2)]));
    assert_eq!((metrics.seen.calls, metrics.helpers.calls), (2, 2));
    assert_eq!(metrics.agents, named(&[("explore", 2)]));
}
