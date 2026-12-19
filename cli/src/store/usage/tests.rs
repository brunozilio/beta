use super::{stop, usage};
use crate::metrics::Stop;
use crate::store::tests::{Fired, store};
use sdk::hook::{Ending, Event, Hook};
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
    let hooks = usage("/home");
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
    let hooks = usage("/home");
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
    let hooks = usage("/home");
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
