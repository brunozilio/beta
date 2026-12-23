use super::{stop, usage};
use crate::metrics::{Stop, use_from};
use crate::store::Personal;
use crate::store::tests::{Fired, store};
use sdk::Past;
use sdk::hook::{By, Ending, Event, Hook};
use sdk::ports::Files;
use sdk::spend::Call;
use testkit::{Memory, said};

fn hook<'h>(hooks: &'h [Box<dyn Hook>], event: &str) -> &'h dyn Hook {
    let found = hooks.iter().find(|hook| hook.event() == event);
    found.map(Box::as_ref).unwrap()
}

#[test]
fn a_turn_stops_as_its_ending_and_its_last_marked_line_say() {
    let limit = "the call limit was reached";
    assert_eq!(stop(&Ending::Failed("x"), limit), Stop::Error);
    assert_eq!(stop(&Ending::Cancelled, limit), Stop::Cancelled);
    assert_eq!(stop(&Ending::Answered(limit), limit), Stop::Limit);
    assert_eq!(
        stop(&Ending::Answered("ok\nresult: done"), limit),
        Stop::Result
    );
    assert_eq!(stop(&Ending::Answered("all good"), limit), Stop::Done);
}

#[test]
fn a_session_is_listed_in_its_folder_from_its_first_saved_message() {
    let files = Memory::default();
    let hooks = usage("/home", None);
    let fired = Fired::new(&files, "0001-a", "/work");
    let messages = [said("a long first turn")];
    let event = Event::MessagesAppended {
        messages: &messages,
    };
    store(&files).append("0001-a", &messages).unwrap();
    assert!(store(&files).list("/work").is_empty());
    fired.run(hook(&hooks, "MessagesAppended"), &event);
    fired.run(hook(&hooks, "MessagesAppended"), &event);
    let listed = store(&files).list("/work");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "0001-a");
    assert_eq!(store(&files).records("0001-a").len(), 1);
}

#[test]
fn a_helper_working_in_another_folder_does_not_move_the_session() {
    let files = Memory::default();
    let hooks = usage("/home", None);
    let mut fired = Fired::new(&files, "0001-a", "/elsewhere");
    fired.main = false;
    let messages = [said("x")];
    let event = Event::MessagesAppended {
        messages: &messages,
    };
    fired.run(hook(&hooks, "MessagesAppended"), &event);
    assert_eq!(store(&files).placed("0001-a"), None);
}

#[test]
fn a_folder_added_in_one_session_is_not_recorded_in_the_next() {
    let files = Memory::default();
    let hooks = usage("/home", None);
    let first = Fired::new(&files, "0001-a", "/work");
    first.run(
        hook(&hooks, "FolderAdded"),
        &Event::FolderAdded { folder: "/shared" },
    );
    assert_eq!(store(&files).folders("0001-a"), vec!["/shared"]);
    let second = Fired::new(&files, "0002-b", "/work");
    let ended = Event::TurnEnd {
        outcome: Ending::Answered("done"),
        began_ms: 0,
        asked: 0,
        first_edit_ms: None,
        calls: &[],
    };
    second.run(hook(&hooks, "TurnEnd"), &ended);
    assert!(store(&files).folders("0002-b").is_empty());
    assert_eq!(store(&files).placed("0002-b").as_deref(), Some("/work"));
}

fn call(model: &str) -> Call {
    Call {
        part: "main".into(),
        model: model.into(),
        at: 7,
        took: 0,
        usage: sdk::Usage::default(),
        cost: Some(0.5),
        task: None,
    }
}

fn lines(files: &Memory, person: Option<&Personal>, model: &str) -> String {
    let hooks = usage("/home", person);
    let fired = Fired::new(files, "0001-a", "/work");
    let call = call(model);
    let event = Event::PostModelCall {
        call: &call,
        label: "main",
        model: "m",
        reply: &said("x"),
        stop: sdk::StopReason::EndTurn,
    };
    fired.run(hook(&hooks, "PostModelCall"), &event);
    files.read("/home/sessions/0001-a.usage").unwrap()
}

#[test]
fn a_call_says_whose_account_it_ran_on_and_for_whom() {
    let files = Memory::default();
    let own = r#"{"providers":{"claude":{"method":"oauth"}}}"#;
    files.write("/own/config.json", own).unwrap();
    assert!(lines(&files, None, "claude:m").ends_with("\"from\":\"server\"}\n"));
    let ana = Personal {
        id: "ana".into(),
        folder: "/own".into(),
        ..Personal::default()
    };
    let told = lines(&files, Some(&ana), "claude:m");
    assert!(
        told.ends_with("\"from\":\"own\",\"by\":\"ana\"}\n"),
        "{told}"
    );
    let told = lines(&files, Some(&ana), "kiro:m");
    assert!(
        told.ends_with("\"from\":\"server\",\"by\":\"ana\"}\n"),
        "{told}"
    );
}

#[test]
fn every_tool_an_agent_runs_is_recorded_and_one_a_hook_runs_for_itself_is_not() {
    let files = Memory::default();
    let hooks = usage("/home", None);
    let mut fired = Fired::new(&files, "0001-a", "/work");
    let used = |fired: &Fired, tool: &str, args: &str| {
        let past = Past {
            tool: tool.into(),
            args: args.into(),
            ok: true,
        };
        let event = Event::PostToolUse {
            past: &past,
            text: "done",
        };
        fired.run(hook(&hooks, "PostToolUse"), &event);
    };
    used(&fired, "Skill", r#"{"skill":"commit"}"#);
    used(&fired, "Grep", "{}");
    fired.main = false;
    used(&fired, "Read", "{}");
    fired.main = true;
    fired.by = By::Hook {
        hook: "guard",
        event: "Stop",
    };
    used(&fired, "Bash", "{}");
    let records = store(&files).records("0001-a");
    let uses: Vec<_> = records.iter().filter_map(use_from).collect();
    let tools: Vec<&str> = uses.iter().map(|used| used.tool.as_str()).collect();
    assert_eq!(tools, ["Skill", "Grep", "Read"]);
    assert_eq!(uses[0].skill.as_deref(), Some("commit"));
    assert!(store(&files).calls("0001-a").is_empty());
}
