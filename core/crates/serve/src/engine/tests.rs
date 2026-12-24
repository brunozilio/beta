use super::*;
use crate::Named;
use crate::tests::{Channel, Connected, LISTENS, Pause, connect, connect_to, hello, opening};
use sdk::Platform;
use std::sync::mpsc;
use std::time::Duration;
use testkit::Bench;

const SEND: &str = "{\"session\":\"s-1\",\"prompt\":{\"text\":\"note it\"}}";
const CLOSE: &str = "{\"session\":\"s-1\"}";
const SPAN: &str =
    "{\"trace\":\"t\",\"id\":\"s\",\"parent\":\"\",\"name\":\"work\",\"start_ms\":1,\"end_ms\":2}";

fn asking(
    connected: &Arc<Connected>,
    method: &'static str,
    params: &'static str,
) -> mpsc::Receiver<Answer> {
    let (done, answer) = mpsc::channel();
    let connected = Arc::clone(connected);
    std::thread::spawn(move || done.send(connected.ask(method, params)));
    answer
}

#[test]
fn closing_a_session_in_the_middle_of_a_turn_stops_the_turn() {
    let (reached, started) = mpsc::channel();
    let (resume, held_back) = mpsc::channel();
    let connected = Arc::new(connect(Channel::pausing(Pause {
        reached: Mutex::new(reached),
        resume: Mutex::new(held_back),
    })));
    hello(&connected, LISTENS);
    connected.ask("session.open", &opening("null")).unwrap();
    let outcome = asking(&connected, "session.send", SEND);
    started.recv_timeout(Duration::from_secs(10)).unwrap();
    let closed = asking(&connected, "session.close", CLOSE);
    while connected.ask("session.open", &opening("null")).is_err() {
        std::thread::sleep(Duration::from_millis(5));
    }
    resume.send(()).unwrap();
    let outcome = outcome
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
        .unwrap();
    assert_eq!(
        outcome.get("ended"),
        Some(&Value::String("cancelled".into())),
        "{}",
        outcome.to_json()
    );
    let closed = closed.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(closed.unwrap(), Value::Null);
}

#[test]
fn a_turn_taken_just_as_the_session_closes_is_refused_before_any_event_or_hook_of_it() {
    let (connected, engine) = connect_to(Channel::default());
    hello(&connected, "[\"*\"]");
    let prompted = "\"hooks\":[{\"id\":9,\"name\":\"prompt\",\"event\":\"UserPromptSubmit\"},";
    let opening = opening("null").replace("\"hooks\":[", prompted);
    connected.ask("session.open", &opening).unwrap();
    let params = json::parse(SEND).unwrap();
    let opened = engine.found(&params).unwrap();
    let before = connected.channel.heard();
    let refused = opened
        .run(Box::new(move |seat| {
            seat.front.closing.store(true, Ordering::SeqCst);
            calls::send(&params)?(seat)
        }))
        .unwrap_err();
    assert!(
        refused.message.contains("the session is closed"),
        "{}",
        refused.message
    );
    assert_eq!(connected.channel.heard(), before);
    let heard = connected.channel.heard();
    let of_the_turn =
        |line: &&String| *line == "event turn_start" || *line == "hook UserPromptSubmit";
    assert_eq!(heard.iter().filter(of_the_turn).count(), 0, "{heard:?}");
}

#[test]
fn opening_a_session_under_an_id_already_open_is_refused_and_the_first_one_stays() {
    let connected = connect(Channel::default());
    hello(&connected, LISTENS);
    connected.ask("session.open", &opening("null")).unwrap();
    connected
        .ask(
            "session.metadata",
            "{\"session\":\"s-1\",\"metadata\":{\"kept\":\"yes\"}}",
        )
        .unwrap();
    let refused = connected.ask("session.open", &opening("null")).unwrap_err();
    assert!(
        refused.message.contains("s-1 is already open")
            && refused.message.contains("session.close"),
        "{}",
        refused.message
    );
    let metadata = connected.ask("session.metadata", CLOSE).unwrap();
    assert_eq!(metadata.get("kept"), Some(&Value::String("yes".into())));
}

fn engine() -> Engine {
    let bench = Arc::new(Bench::default());
    Engine::new(Arc::new(Machine {
        http: bench.clone(),
        clock: bench.clone(),
        random: bench,
        platform: Platform {
            os: "linux".into(),
            arch: "x64".into(),
        },
        engine: Named {
            name: "demo".into(),
            version: "1.0.0".into(),
            build: "test".into(),
        },
        home: "/home".into(),
    }))
}

fn span() -> Value {
    Value::Object(vec![("span".to_string(), json::parse(SPAN).unwrap())])
}

#[test]
fn a_span_of_the_channel_is_dropped_while_telemetry_is_off() {
    let engine = engine();
    engine.notified("telemetry.span", &span());
    assert!(held(&engine.loose).is_empty());
    engine
        .hello(
            &json::parse(
                "{\"protocol\":2,\"client\":{\"name\":\"test\",\"version\":\"1\"},\"listens\":[]}",
            )
            .unwrap(),
        )
        .unwrap();
    engine.notified("telemetry.span", &span());
    assert!(held(&engine.loose).is_empty());
}

#[test]
fn a_span_of_the_channel_is_kept_once_hello_gave_telemetry() {
    let engine = engine();
    let greeting = "{\"protocol\":2,\"client\":{\"name\":\"test\",\"version\":\"1\"},\"listens\":[],\"telemetry\":{\"endpoint\":\"https://collector.example\",\"headers\":{},\"attributes\":{}}}";
    engine.hello(&json::parse(greeting).unwrap()).unwrap();
    engine.notified("telemetry.span", &span());
    assert_eq!(held(&engine.loose).len(), 1);
}

#[test]
fn a_session_opens_as_soon_as_the_connection_that_asks_for_it_is_read() {
    let (connected, started) = connect_to(Channel::default());
    let engine = Engine::new(Arc::clone(&started.machine));
    let asks = |method: &'static str, params: &str| {
        let params = json::parse(params).unwrap();
        let asked = Asked {
            id: 1,
            method,
            params: &params,
        };
        engine.handle(&connected.peer, asked)
    };
    let greeting = format!("{{\"protocol\":2,\"listens\":{LISTENS}}}");
    asks("hello", &greeting).unwrap();
    let opened = asks("session.open", &opening("null")).unwrap();
    assert_eq!(opened.get("id"), Some(&Value::String("s-1".into())));
    engine.closed();
}
