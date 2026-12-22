use super::super::inbox::Inbox;
use super::{Beside, Over, Telling};
use json::Value;
use sdk::ports::{Job, Output, Progress, Shell};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Machine {
    exit: Mutex<Option<i32>>,
}

impl Shell for Machine {
    fn run_with(
        &self,
        _command: &str,
        _folder: &str,
        _timeout_ms: u64,
        _env: &[(&str, &str)],
    ) -> Result<Output, String> {
        Err(String::new())
    }

    fn start(&self, _command: &str, _folder: &str) -> Result<String, String> {
        Err(String::new())
    }

    fn read(&self, _id: &str) -> Result<Progress, String> {
        Err("read by the agent alone".to_string())
    }

    fn stop(&self, id: &str) -> Result<Progress, String> {
        assert_eq!(id, "bg_1");
        *self.exit.lock().unwrap() = Some(-1);
        Err(String::new())
    }

    fn log(&self, id: &str) -> Result<String, String> {
        match id {
            "bg_1" => Ok("one\ntwo\n".to_string()),
            _ => Err("no such job".to_string()),
        }
    }

    fn jobs(&self) -> Vec<Job> {
        let exit = *self.exit.lock().unwrap();
        vec![Job {
            id: "bg_1".to_string(),
            command: "make".to_string(),
            exit,
        }]
    }
}

#[derive(Default)]
struct Heard(Mutex<Vec<Value>>);

impl Telling for Heard {
    fn tell(&self, event: Value) {
        self.0.lock().unwrap().push(event);
    }

    fn named(&self, _job: &str) -> Option<String> {
        Some("the build".to_string())
    }

    fn say_to(&self, _thread: &str, _said: &str) {}

    fn halt(&self, _thread: &str) {}
}

impl Heard {
    fn after(&self, count: usize) -> Value {
        let start = Instant::now();
        loop {
            if let Some(event) = self.0.lock().unwrap().get(count) {
                return event.clone();
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(5));
        }
    }
}

fn word(event: &Value, name: &str) -> String {
    let said = event.get(name).and_then(Value::as_str);
    said.unwrap_or_default().to_string()
}

#[test]
fn a_job_is_told_when_it_starts_and_ends_and_its_log_only_when_asked() {
    let (shell, heard, inbox) = (Machine::default(), Heard::default(), Inbox::default());
    let beside = Beside {
        shell: &shell,
        inbox: &inbox,
        printer: &heard,
    };
    thread::scope(|scope| {
        scope.spawn(|| beside.watch());
        let _over = Over::of(&inbox);
        let begun = heard.after(0);
        assert_eq!(word(&begun, "type"), "job");
        assert_eq!(word(&begun, "name"), "the build");
        assert!(begun.get("exit").is_none());
        inbox.take(r#"{"type":"look","id":7,"job":"bg_1","from":4}"#);
        let log = heard.after(1);
        assert_eq!(log.get("id").and_then(Value::as_f64), Some(7.0));
        assert_eq!(word(&log, "text"), "two\n");
        assert_eq!(log.get("end").and_then(Value::as_f64), Some(8.0));
        inbox.take(r#"{"type":"look","id":8,"job":"bg_9"}"#);
        assert_eq!(word(&heard.after(2), "error"), "no such job");
        inbox.take(r#"{"type":"end","job":"bg_1"}"#);
        let ended = heard.after(3);
        assert_eq!(ended.get("exit").and_then(Value::as_f64), Some(-1.0));
        assert_eq!(word(&ended, "tail"), "one\ntwo\n");
    });
    assert_eq!(heard.0.lock().unwrap().len(), 4);
}
