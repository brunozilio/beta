use super::{World, assembled};
use ::commands::{Handoff, Remote, Status, handle, views};
use std::sync::Mutex;

#[derive(Default)]
struct Recorder {
    moved: Mutex<Vec<(String, String)>>,
    listed: Mutex<Vec<(String, String)>>,
    held: bool,
    retreated: Mutex<usize>,
}

impl Remote for Recorder {
    fn start(&self, _session: &str, _status: Status) -> Result<String, String> {
        Err("no phone here".to_string())
    }

    fn watchers(&self) -> usize {
        0
    }

    fn leave(&self) {}

    fn stop(&self) -> Result<(), String> {
        Ok(())
    }

    fn linked(&self) -> bool {
        true
    }

    fn paired(&self) -> bool {
        false
    }

    fn headless(&self) -> bool {
        self.held
    }

    fn retreat(&self) -> Result<(), String> {
        *self.retreated.lock().unwrap() += 1;
        Ok(())
    }

    fn busy(&self, _busy: bool) {}

    fn status(&self, _status: Status) {}

    fn background(&self, handoff: &Handoff) -> Result<(), String> {
        let moved = (handoff.resume.to_string(), handoff.prompt.to_string());
        self.moved.lock().unwrap().push(moved);
        Ok(())
    }

    fn fleet(&self, status: Status, moved: &str) -> Result<(), String> {
        let listed = (status.session, moved.to_string());
        self.listed.lock().unwrap().push(listed);
        Ok(())
    }
}

#[test]
fn left_on_an_empty_prompt_moves_the_conversation_to_the_background_and_lists_it_selected() {
    let world = World::default();
    let remote = Recorder::default();
    let before = assembled(&world, (0, true), Some(&remote), |app| {
        assert_eq!(views::fleet::sessions(app, &[]), Ok(()));
        assert_eq!(handle(app, "hello"), Ok(()));
        let before = app.session.id().to_string();
        assert_eq!(views::fleet::sessions(app, &[]), Ok(()));
        assert!(app.session.messages().is_empty());
        before
    });
    assert_eq!(
        *remote.moved.lock().unwrap(),
        [(before.clone(), String::new())]
    );
    let listed = remote.listed.lock().unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].1, "");
    assert_eq!(listed[1].1, before);
}

#[test]
fn background_in_a_session_the_daemon_runs_only_sends_its_terminal_to_the_list() {
    let world = World::default();
    let remote = Recorder {
        held: true,
        ..Recorder::default()
    };
    assembled(&world, (0, true), Some(&remote), |app| {
        assert_eq!(handle(app, "hello"), Ok(()));
        let before = app.session.messages().len();
        assert_eq!(handle(app, "/background"), Ok(()));
        assert_eq!(app.session.messages().len(), before);
        assert_eq!(handle(app, "/background go on"), Ok(()));
        assert!(app.session.messages().len() > before);
    });
    assert_eq!(*remote.retreated.lock().unwrap(), 2);
    assert!(remote.moved.lock().unwrap().is_empty());
}
