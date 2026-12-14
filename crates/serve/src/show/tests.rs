use super::event;
use sdk::Show;
use sdk::front::Task;

#[test]
fn what_a_channel_shows_on_its_own_never_crosses_to_the_engine_events() {
    let tasks = [("write".to_string(), Task::Running)];
    assert!(event(&Show::Running("printed"), 0).is_none());
    assert!(event(&Show::Tasks(&tasks), 0).is_none());
}

#[test]
fn a_note_crosses_as_a_note_event() {
    let said = event(&Show::Note("retrying"), 0).map(|value| value.to_json());
    assert_eq!(
        said.as_deref(),
        Some(r#"{"type":"note","text":"retrying"}"#)
    );
}
