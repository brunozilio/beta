use super::super::inbox::Inbox;
use super::tools;
use json::Value;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use testkit::Rig;

#[derive(Clone, Default)]
struct Out(Arc<Mutex<Vec<u8>>>);

impl Write for Out {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn asked(at: usize, args: &str, reply: &'static str) -> (Result<String, String>, String) {
    let (out, inbox) = (Out::default(), Inbox::default());
    let tools = tools(out.clone(), inbox.clone());
    let fed = thread::spawn(move || {
        thread::sleep(Duration::from_millis(20));
        inbox.take(reply);
        inbox.close();
    });
    let rig = Rig::default();
    let args = json::parse(args).unwrap();
    let told = tools[at].run(&rig.ctx(), &args);
    fed.join().unwrap();
    let line = String::from_utf8(out.0.lock().unwrap().clone()).unwrap();
    (told, line)
}

#[test]
fn a_read_goes_to_the_board_as_one_line_and_its_answer_comes_back() {
    let (told, line) = asked(
        0,
        r#"{"tool":"get_task","arguments":"{\"id\":\"a\"}"}"#,
        r#"{"type":"board","id":1,"told":{"title":"Ship"}}"#,
    );
    assert_eq!(told.unwrap(), r#"{"title":"Ship"}"#);
    let line = json::parse(line.trim()).unwrap();
    let field = |name: &str| line.get(name).and_then(Value::as_str).unwrap_or("");
    assert_eq!(
        (field("type"), field("kind"), field("tool")),
        ("board", "read", "get_task")
    );
    assert_eq!(line.get("arguments").unwrap().to_json(), r#"{"id":"a"}"#);
}

#[test]
fn a_refusal_of_the_board_and_a_board_that_left_are_errors() {
    let refused = r#"{"type":"board","id":1,"error":"no such task"}"#;
    assert_eq!(asked(1, "{}", refused).0.unwrap_err(), "no such task");
    let left = asked(0, "{}", r#"{"type":"permission","id":1,"allow":true}"#);
    assert!(left.0.unwrap_err().contains("did not answer"));
}

#[test]
fn arguments_that_are_no_object_never_leave_the_session() {
    for wrong in [r#"{"arguments":"[1]"}"#, r#"{"arguments":"{"}"#] {
        let (told, line) = asked(0, wrong, "{}");
        assert!(told.unwrap_err().contains("arguments"));
        assert_eq!(line, "");
    }
}

#[test]
fn only_reading_goes_without_asking_the_person() {
    let tools = tools(Out::default(), Inbox::default());
    assert!(tools[0].read_only() && !tools[1].read_only());
    assert!(tools.iter().all(|tool| tool.main_only()));
}
