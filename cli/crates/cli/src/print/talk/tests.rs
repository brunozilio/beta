use super::{Said, approve};
use crate::print::args::Format;
use crate::print::front::Printer;
use crate::print::inbox::Inbox;
use builtin::tools::review::{BYPASS, MANUAL, PLAN};
use json::Value;
use sdk::front::Request;
use sdk::{Answer, Front, Question};
use std::sync::Mutex;

#[derive(Default)]
struct Heard {
    events: Mutex<Vec<Value>>,
    moved: Mutex<Vec<String>>,
}

impl Said for Heard {
    fn say(&self, event: Value) {
        self.events.lock().unwrap().push(event);
    }

    fn number(&self) -> u64 {
        self.events.lock().unwrap().len() as u64 + 1
    }

    fn moved(&self, mode: &str) {
        self.moved.lock().unwrap().push(mode.to_string());
    }

    fn remember(&self, tool: &str) {
        self.moved.lock().unwrap().push(format!("always {tool}"));
    }
}

fn ask(heard: &Heard, inbox: &Inbox, questions: &[Question]) -> Option<Vec<Vec<String>>> {
    super::ask(heard, inbox, (None, questions))
}

#[test]
fn a_question_names_the_tool_that_signs_it_and_no_other() {
    let inbox = Inbox::default();
    inbox.take(r#"{"type":"answer","id":1,"answers":[["A"]]}"#);
    inbox.take(r#"{"type":"answer","id":2,"answers":[["B"]]}"#);
    let out = std::sync::Arc::new(Mutex::new(Vec::new()));
    let printer = Printer::new(Shared(out.clone()), Format::Jsonl).talking(inbox);
    assert_eq!(printer.ask(&[]), Some(vec![vec!["A".to_string()]]));
    let picks = printer.ask_from("DrawScreen", &[]);
    assert_eq!(picks, Some(vec![vec!["B".to_string()]]));
    let told = String::from_utf8(out.lock().unwrap().clone()).unwrap();
    let lines: Vec<&str> = told.lines().collect();
    assert_eq!(
        lines,
        [
            r#"{"type":"question","id":1,"tool":null,"questions":[]}"#,
            r#"{"type":"question","id":2,"tool":"DrawScreen","questions":[]}"#,
        ]
    );
}

struct Shared(std::sync::Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Shared {
    fn write(&mut self, piece: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(piece)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn kind(event: &Value) -> &str {
    event.get("type").and_then(Value::as_str).unwrap()
}

#[test]
fn an_approval_is_asked_as_an_event_and_only_an_explicit_allow_says_yes() {
    let heard = Heard::default();
    let inbox = Inbox::default();
    inbox.take(r#"{"type":"permission","id":1,"allow":true}"#);
    inbox.take(r#"{"type":"permission","id":2,"allow":"yes"}"#);
    let args = json::parse(r#"{"command":"npm test"}"#).unwrap();
    let request = Request {
        tool: "Bash",
        args: &args,
        preview: None,
        reason: Some("runs a command"),
        from: None,
    };
    assert_eq!(approve(&heard, &inbox, &request), Answer::Yes);
    assert_eq!(approve(&heard, &inbox, &request), Answer::No);
    let events = heard.events.lock().unwrap();
    assert_eq!(kind(&events[0]), "permission");
    assert_eq!(events[0].get("tool").and_then(Value::as_str), Some("Bash"));
    assert_eq!(events[0].get("input"), Some(&args));
}

#[test]
fn questions_are_asked_whole_and_answered_with_a_list_of_picks_each() {
    let heard = Heard::default();
    let inbox = Inbox::default();
    inbox.take(r#"{"type":"answer","id":1,"answers":[["At $50"],["Yes","Show it"]]}"#);
    let choices = [("At $50".to_string(), "inclusive".to_string())];
    let questions = [
        Question {
            header: "Limit",
            text: "When is shipping free?",
            choices: &choices,
            multi: false,
        },
        Question {
            header: "Show",
            text: "Show what is left?",
            choices: &[],
            multi: true,
        },
    ];
    let picks = ask(&heard, &inbox, &questions).unwrap();
    assert_eq!(
        picks,
        vec![
            vec!["At $50".to_string()],
            vec!["Yes".to_string(), "Show it".to_string()]
        ]
    );
    let events = heard.events.lock().unwrap();
    assert_eq!(kind(&events[0]), "question");
    let asked = events[0]
        .get("questions")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(asked.len(), 2);
}

fn plan_questions(choices: &[(String, String)]) -> [Question<'_>; 1] {
    [Question {
        header: PLAN,
        text: "# Free shipping",
        choices,
        multi: false,
    }]
}

#[test]
fn a_plan_review_is_its_own_event_and_an_approval_moves_the_mode() {
    let choices = [BYPASS, MANUAL].map(|label| (label.to_string(), String::new()));
    let heard = Heard::default();
    let inbox = Inbox::default();
    inbox.take(r#"{"type":"review","id":1,"verdict":"bypass"}"#);
    let picks = ask(&heard, &inbox, &plan_questions(&choices));
    assert_eq!(picks, Some(vec![vec![BYPASS.to_string()]]));
    assert_eq!(*heard.moved.lock().unwrap(), vec!["bypass".to_string()]);
    let events = heard.events.lock().unwrap();
    assert_eq!(kind(&events[0]), "review");
    let pages = events[0].get("pages").and_then(Value::as_array).unwrap();
    assert_eq!(
        pages[0].get("text").and_then(Value::as_str),
        Some("# Free shipping")
    );
}

#[test]
fn an_approval_may_name_the_mode_the_work_goes_on_in() {
    let choices = [BYPASS, MANUAL].map(|label| (label.to_string(), String::new()));
    let questions = plan_questions(&choices);
    let (heard, inbox) = (Heard::default(), Inbox::default());
    inbox.take(r#"{"type":"review","id":1,"verdict":"manual","mode":"accept_edits"}"#);
    assert!(ask(&heard, &inbox, &questions).is_some());
    assert_eq!(*heard.moved.lock().unwrap(), ["accept_edits"]);
}

#[test]
fn a_change_asked_for_a_plan_is_handed_back_and_leaves_the_mode() {
    let choices = [BYPASS, MANUAL].map(|label| (label.to_string(), String::new()));
    let heard = Heard::default();
    let inbox = Inbox::default();
    inbox.take(r#"{"type":"review","id":1,"verdict":"change","text":"Add a test"}"#);
    let picks = ask(&heard, &inbox, &plan_questions(&choices));
    assert_eq!(picks, Some(vec![vec!["Add a test".to_string()]]));
    assert!(heard.moved.lock().unwrap().is_empty());
}

#[test]
fn input_that_ends_before_a_reply_declines() {
    let heard = Heard::default();
    let inbox = Inbox::default();
    inbox.close();
    assert_eq!(ask(&heard, &inbox, &[]), None);
}

#[test]
fn always_is_offered_with_its_scope_and_remembered_only_when_it_was_offered() {
    let heard = Heard::default();
    let inbox = Inbox::default();
    for id in [1, 2] {
        inbox.take(&format!(
            r#"{{"type":"permission","id":{id},"allow":true,"always":true}}"#
        ));
    }
    let args = json::parse(r#"{"command":"cargo test --quiet"}"#).unwrap();
    let plain = Request {
        tool: "Bash",
        args: &args,
        preview: None,
        reason: None,
        from: None,
    };
    assert_eq!(approve(&heard, &inbox, &plain), Answer::Yes);
    let warned = Request {
        reason: Some("touches a secret"),
        ..plain
    };
    assert_eq!(approve(&heard, &inbox, &warned), Answer::Yes);
    let events = heard.events.lock().unwrap();
    let offered = |at: usize| events[at].get("always").and_then(Value::as_str);
    assert!(offered(0).is_some_and(|scope| scope.starts_with("Bash(cargo test")));
    assert_eq!(offered(1), None);
    assert_eq!(*heard.moved.lock().unwrap(), ["always Bash"]);
}

#[test]
fn a_plan_approved_with_its_text_edited_hands_the_edited_one_back() {
    let choices = [BYPASS, MANUAL].map(|label| (label.to_string(), String::new()));
    let heard = Heard::default();
    let inbox = Inbox::default();
    inbox.take(r#"{"type":"review","id":1,"verdict":"manual","plan":"1. Two"}"#);
    inbox.take(r#"{"type":"review","id":2,"verdict":"change","text":"No","plan":"1. Two"}"#);
    let picks = ask(&heard, &inbox, &plan_questions(&choices));
    assert_eq!(
        picks,
        Some(vec![vec![MANUAL.to_string(), "1. Two".to_string()]])
    );
    assert_eq!(*heard.moved.lock().unwrap(), vec!["default".to_string()]);
    let picks = ask(&heard, &inbox, &plan_questions(&choices));
    assert_eq!(picks, Some(vec![vec!["No".to_string()]]));
}
