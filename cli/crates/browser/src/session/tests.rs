use std::sync::mpsc::channel;
use std::thread::{self, JoinHandle};

use super::*;
use crate::hub::Hub;
use crate::tools::{output, read_only};
use crate::value::{list, number, texts, whole};

fn browser(device: &str) -> BrowserInfo {
    BrowserInfo::from_json(&object(vec![
        ("deviceId", string(device)),
        ("platform", string("mac")),
    ]))
    .unwrap()
}

fn fake_extension(hub: &Hub, device: &str, answer: fn(&Value) -> String) -> JoinHandle<Vec<Value>> {
    let (outbox, inbox) = channel::<String>();
    hub.link(browser(device), outbox);
    let answering = hub.clone();
    let device = device.to_string();
    thread::spawn(move || {
        let mut seen = Vec::new();
        for sent in inbox {
            let message = json::parse(&sent).unwrap();
            if text(&message, "type") != "call" {
                continue;
            }
            let reply = json::parse(&answer(&message)).unwrap();
            answering.answer(&device, whole(&message, "id").unwrap(), Ok(reply));
            seen.push(message);
        }
        seen
    })
}

fn echo(message: &Value) -> String {
    let input = message.get("input").unwrap();
    if is_true(input, "fail") {
        return r#"{"content":[{"type":"text","text":"boom"}],"isError":true}"#.to_string();
    }
    format!(
        r#"{{"content":[{{"type":"text","text":"ran {}"}},{{"type":"image","data":"QUJD","mimeType":"image/png"}}],"isError":false,"tabs":[{{"id":1}}]}}"#,
        text(message, "tool")
    )
}

fn session<'a>(
    hub: &Hub,
    root: &'a Path,
    ask: Option<&'a Ask>,
    cancel: &'a AtomicBool,
) -> Session<'a> {
    Session {
        key: "s",
        link: Link::Local(hub.clone()),
        root,
        ask,
        cancel,
        connect_wait: Duration::ZERO,
        relayed: false,
    }
}

fn root(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("browser-session-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn without_a_browser_every_page_tool_says_how_to_connect_one() {
    let (hub, cancel, root) = (Hub::default(), AtomicBool::new(false), root("none"));
    let answer = session(&hub, &root, None, &cancel).call("tabs_context_mcp", &object(vec![]));
    assert_eq!(output(&answer), Err(no_browser()));
    let listed =
        session(&hub, &root, None, &cancel).call("list_connected_browsers", &object(vec![]));
    assert!(is_true(&listed, "isError"));
}

struct Station;

impl crate::relayed::Elsewhere for Station {
    fn call(&self, name: &str, _: &Value, _: &dyn Fn() -> bool) -> Option<Result<Value, String>> {
        Some(Ok(text_result(format!("station ran {name}"), false)))
    }
}

#[test]
fn the_server_browser_is_used_only_when_no_browser_is_connected() {
    let (hub, cancel, root) = (Hub::default(), AtomicBool::new(false), root("fallback"));
    let nothing = object(vec![]);
    let fresh = AtomicBool::new(false);
    let mut patient = session(&hub, &root, None, &cancel);
    patient.connect_wait = std::time::Duration::from_secs(5);
    let back = {
        let hub = hub.clone();
        thread::spawn(move || {
            thread::sleep(std::time::Duration::from_millis(300));
            let (outbox, inbox) = channel::<String>();
            hub.link(browser("back"), outbox);
            inbox
        })
    };
    assert!(
        patient
            .through((&Station, &fresh), "navigate", &nothing)
            .is_none()
    );
    drop(back.join().unwrap());
    hub.drop_all();
    let alone =
        session(&hub, &root, None, &cancel).through((&Station, &fresh), "navigate", &nothing);
    let text = output(&alone.unwrap().unwrap()).unwrap().text;
    assert!(text.contains("station ran navigate"), "{text}");
    let (outbox, _inbox) = channel::<String>();
    hub.link(browser("a"), outbox);
    let connected =
        session(&hub, &root, None, &cancel).through((&Station, &fresh), "navigate", &nothing);
    assert!(connected.is_none());
}

#[test]
fn a_call_reaches_the_extension_and_comes_back_with_its_images() {
    let (hub, cancel, root) = (Hub::default(), AtomicBool::new(false), root("call"));
    let extension = fake_extension(&hub, "a", echo);
    let input = object(vec![
        ("tabId", number(1.0)),
        ("action", string("screenshot")),
        ("save_to_disk", Value::Bool(true)),
    ]);
    let answer = session(&hub, &root, None, &cancel).call("computer", &input);
    assert!(answer.get("tabs").is_none());
    let shown = output(&answer).unwrap();
    assert!(
        shown.text.starts_with("ran computer\nSaved to: "),
        "{}",
        shown.text
    );
    assert_eq!(
        (
            shown.images[0].media_type.as_str(),
            shown.images[0].data.as_str()
        ),
        ("image/png", "QUJD")
    );
    let listed = texts(
        &session(&hub, &root, None, &cancel).call("list_connected_browsers", &object(vec![])),
    );
    assert!(
        listed.contains(r#""deviceId":"a""#) && listed.contains(r#""inUse":true"#),
        "{listed}"
    );
    drop(hub);
    drop(extension);
}

#[test]
fn a_batch_runs_in_order_and_stops_at_the_first_error() {
    let (hub, cancel, root) = (Hub::default(), AtomicBool::new(false), root("batch"));
    let extension = fake_extension(&hub, "a", echo);
    let batch = json::parse(
        r#"{"actions":[
                {"name":"navigate","input":{"url":"a.com","tabId":1}},
                {"name":"computer","input":{"action":"left_click","tabId":1,"fail":true}},
                {"name":"get_page_text","input":{"tabId":1}}
            ]}"#,
    )
    .unwrap();
    let answer = session(&hub, &root, None, &cancel).call("browser_batch", &batch);
    assert!(is_true(&answer, "isError"));
    let shown = texts(&answer);
    assert!(shown.contains("[1/3] navigate: ran navigate"), "{shown}");
    assert!(shown.contains("[2/3] computer: boom"), "{shown}");
    assert!(
        shown.ends_with("the remaining 1 action(s) did not run."),
        "{shown}"
    );
    assert_eq!(
        list(&answer, "content")
            .iter()
            .filter(|part| text(part, "type") == "image")
            .count(),
        1
    );
    assert!(!read_only("browser_batch", &batch));
    let reading = json::parse(r#"{"actions":[{"name":"read_page","input":{"tabId":1}},{"name":"computer","input":{"action":"screenshot","tabId":1}}]}"#).unwrap();
    assert!(read_only("browser_batch", &reading));
    drop(extension);
}

#[test]
fn find_ranks_the_candidates_the_page_sent_or_lets_the_model_pick() {
    let (hub, cancel, root) = (Hub::default(), AtomicBool::new(false), root("find"));
    let _extension = fake_extension(&hub, "a", |_| {
        r#"{"candidates":[{"ref":"ref_1","role":"button","name":"Sign in","interactive":true},{"ref":"ref_2","role":"link","name":"Home"}]}"#.to_string()
    });
    let query = object(vec![
        ("query", string("sign in button")),
        ("tabId", number(1.0)),
    ]);
    let found = texts(&session(&hub, &root, None, &cancel).call("find", &query));
    assert!(
        found.starts_with("Found 1 matching element:") && found.contains("ref_1"),
        "{found}"
    );
    let ask: Ask = Arc::new(|_, _| Some(r#"{"refs":["ref_2"],"more":false}"#.to_string()));
    let picked = texts(&session(&hub, &root, Some(&ask), &cancel).call("find", &query));
    assert!(
        picked.contains("ref_2") && !picked.contains("ref_1"),
        "{picked}"
    );
}

#[test]
fn several_browsers_need_a_choice_and_select_browser_makes_it() {
    let (hub, cancel, root) = (Hub::default(), AtomicBool::new(false), root("several"));
    let _a = fake_extension(&hub, "a", echo);
    let _b = fake_extension(&hub, "b", echo);
    let tabs = session(&hub, &root, None, &cancel).call("tabs_context_mcp", &object(vec![]));
    assert!(texts(&tabs).starts_with("Several browsers are connected"));
    let chosen = session(&hub, &root, None, &cancel)
        .call("select_browser", &object(vec![("deviceId", string("b"))]));
    assert!(
        texts(&chosen).starts_with("Selected browser \"Chrome\" (b)"),
        "{}",
        texts(&chosen)
    );
    let tabs = session(&hub, &root, None, &cancel).call("tabs_context_mcp", &object(vec![]));
    assert_eq!(texts(&tabs), "ran tabs_context_mcp");
    let missing = session(&hub, &root, None, &cancel)
        .call("select_browser", &object(vec![("deviceId", string("z"))]));
    assert!(is_true(&missing, "isError"));
}
