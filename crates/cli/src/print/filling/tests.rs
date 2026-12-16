use super::answers;
use crate::print::testing::{kind, talking};
use commands::{Console, Filled, Step};
use json::Value;
use sdk::ports::{Arrival, Callback, Listening};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[derive(Default)]
struct Cancels(Mutex<Vec<bool>>, AtomicBool);

impl Callback for Cancels {
    fn listen(&self, _port: u16, _path: &str) -> Result<Listening, String> {
        Err("no listener in this test".to_string())
    }

    fn next(&self, _listener: usize, _state: &str, _others: &[&str]) -> Result<Arrival, String> {
        Err("no listener in this test".to_string())
    }

    fn code(&self, _answer: usize) -> Result<String, String> {
        Err("no code in this test".to_string())
    }

    fn redirect(&self, _answer: usize, _to: &str) -> Result<(), String> {
        Ok(())
    }

    fn finish(&self, _answer: usize, _error: Option<&str>) -> Result<(), String> {
        Ok(())
    }

    fn cancel(&self, cancelled: bool) {
        self.0.lock().unwrap().push(cancelled);
        self.1.store(cancelled, Ordering::SeqCst);
    }
}

fn steps() -> Vec<Step> {
    vec![
        Step {
            header: "Place".to_string(),
            title: "Where?".to_string(),
            choices: vec!["Cloud".to_string()],
            ..Step::default()
        },
        Step {
            header: "Token".to_string(),
            title: "Paste it".to_string(),
            secret: true,
            needs: Some((0, "Cloud".to_string())),
            fills: vec![("site".to_string(), "x".to_string())],
            ..Step::default()
        },
    ]
}

#[test]
fn a_form_sends_its_steps_and_takes_every_answer_back_or_a_close() {
    let (printer, sink, _) = talking(&[
        r#"{"type":"console","id":1,"value":{"done":["Cloud","secret"]}}"#,
        r#"{"type":"console","id":2,"value":"back"}"#,
        r#"{"type":"console","id":3,"closed":true}"#,
    ]);
    let done = Filled::Done(vec!["Cloud".to_string(), "secret".to_string()]);
    assert_eq!(printer.form(&steps(), "Connect", true), Ok(done));
    assert_eq!(printer.form(&steps(), "Connect", true), Ok(Filled::Back));
    assert_eq!(printer.form(&steps(), "Connect", true), Ok(Filled::Left));
    assert_eq!(
        sink.events()[0].to_json(),
        r#"{"type":"dialog","id":1,"kind":"form","steps":[{"header":"Place","title":"Where?","choices":["Cloud"],"fills":[],"secret":false,"needs":null,"optional":false},{"header":"Token","title":"Paste it","choices":[],"fills":[["site","x"]],"secret":true,"needs":[0,"Cloud"],"optional":false}],"submit":"Connect","back":true}"#
    );
}

#[test]
fn a_form_answer_of_the_wrong_size_or_a_back_it_does_not_offer_leaves_it() {
    let answered = |text: &str| json::parse(text).unwrap();
    assert_eq!(
        answers(&answered(r#"{"done":["a"]}"#), 2, true),
        Filled::Left
    );
    assert_eq!(answers(&answered(r#""back""#), 2, false), Filled::Left);
    let odd = answers(&answered(r#"{"done":["a",3]}"#), 2, false);
    assert_eq!(odd, Filled::Done(vec!["a".to_string(), String::new()]));
}

#[test]
fn a_sign_in_runs_while_its_dialog_is_open_and_says_when_it_ends() {
    let (printer, sink, _) = talking(&[]);
    let callback = Cancels::default();
    let mut ran = false;
    let finished = printer.signing("Sign in", &callback, &mut || ran = true);
    assert_eq!(finished, Ok(true));
    assert!(ran);
    let events = sink.events();
    assert_eq!(field(&events[0], "kind"), "signing");
    assert_eq!(events[1].to_json(), r#"{"type":"dialog_closed","id":1}"#);
    assert_eq!(*callback.0.lock().unwrap(), [false, false]);
}

#[test]
fn closing_the_sign_in_dialog_cancels_the_sign_in() {
    let (printer, sink, _) = talking(&[r#"{"type":"console","id":1,"closed":true}"#]);
    let callback = Cancels::default();
    let mut work = || {
        while !callback.1.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    assert_eq!(printer.signing("Sign in", &callback, &mut work), Ok(false));
    assert_eq!(*callback.0.lock().unwrap(), [false, true, false]);
    assert_eq!(kind(&sink.events()[1]), "dialog_closed");
}

#[test]
fn an_edit_sends_the_file_and_writes_back_only_a_new_text() {
    let folder = std::env::temp_dir().join(format!(
        "{}-print-edit-{}",
        sys::brand::name(),
        std::process::id()
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("MEMORY.md");
    std::fs::write(&path, "old").unwrap();
    let path = path.to_string_lossy().into_owned();
    let (printer, sink, _) = talking(&[
        r#"{"type":"console","id":1,"value":"new"}"#,
        r#"{"type":"console","id":2,"closed":true}"#,
    ]);
    assert!(printer.edit(&path).is_ok());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
    assert!(printer.edit(&path).is_ok());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
    let events = sink.events();
    assert_eq!(field(&events[0], "path"), path);
    assert_eq!(field(&events[0], "content"), "old");
    assert_eq!(field(&events[1], "content"), "new");
    let _ = std::fs::remove_dir_all(folder);
}

fn field<'a>(event: &'a Value, key: &str) -> &'a str {
    event.get(key).and_then(Value::as_str).unwrap_or("")
}
