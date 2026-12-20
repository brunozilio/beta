use super::super::{Screen, Ui};
use super::*;
use remote::Phone;
use sdk::front::Request;
use sdk::{Answer, Front, Show};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use ui::terminal::Terminal;

const WEB: u64 = 9;

type Heard = Arc<Mutex<Vec<Value>>>;

fn screen() -> (Screen<Vec<u8>>, Heard) {
    let ui: Ui<Vec<u8>> = Arc::new(Mutex::new(Terminal::new(Vec::new(), Vec::new(), false)));
    let screen = Screen::new(ui);
    let heard = Heard::default();
    let kept = Arc::clone(&heard);
    screen
        .mirrors
        .followers
        .wire(Box::new(move |_, event| lock(&kept).push(event)));
    (screen, heard)
}

fn kinds(heard: &Heard) -> Vec<String> {
    let events = lock(heard);
    let kind = |event: &Value| {
        event
            .get("type")
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    events.iter().filter_map(kind).collect()
}

fn asked(heard: &Heard) -> u64 {
    let start = Instant::now();
    loop {
        let found = lock(heard).iter().find_map(|event| {
            let asks = event.get("type")?.as_str()? == "permission";
            asks.then(|| event.get("id")?.as_f64())?
        });
        if let Some(id) = found {
            return id as u64;
        }
        assert!(start.elapsed() < Duration::from_secs(5), "timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_follower_gets_what_was_said_then_each_thing_as_it_happens_until_it_leaves() {
    let (screen, heard) = screen();
    screen.echo("fix the login").unwrap();
    screen.mirrors.heard(Phone::Following { phone: WEB });
    assert_eq!(kinds(&heard), ["snapshot", "settings"]);
    let snapshot = lock(&heard)[0].to_json();
    assert!(snapshot.contains("fix the login"), "{snapshot}");
    lock(&heard).clear();
    screen.show(&Show::Text("on it"));
    screen.name("login");
    screen.name("login");
    assert_eq!(kinds(&heard), ["text", "settings"]);
    screen.mirrors.heard(Phone::Left { phone: WEB });
    screen.show(&Show::Text("more"));
    assert_eq!(lock(&heard).len(), 2);
}

#[test]
fn what_a_tool_printed_reaches_a_follower_without_terminal_codes() {
    let said = event(&Op::Print("\x1b[31mred\x1b[0m".to_string()));
    assert_eq!(said.to_json(), r#"{"type":"print","text":"red"}"#);
    let result = event(&Op::Result {
        name: "Bash".to_string(),
        ok: true,
        text: "\x1b]0;title\x07done".to_string(),
        diff: None,
    });
    assert!(!result.to_json().contains("title"), "{}", result.to_json());
}

#[test]
fn a_follower_answers_an_approval_once_and_a_late_one_still_sees_it_asked() {
    let (screen, heard) = screen();
    let args = Value::Null;
    let request = Request {
        tool: "Bash",
        args: &args,
        preview: None,
        reason: None,
        from: None,
    };
    screen.mirrors.heard(Phone::Following { phone: WEB + 1 });
    for (allow, wanted) in [(true, Answer::Yes), (false, Answer::No)] {
        lock(&heard).clear();
        let answer = thread::scope(|scope| {
            let asking = scope.spawn(|| screen.approve(&request));
            thread::sleep(Duration::from_millis(60));
            screen.mirrors.heard(Phone::Following { phone: WEB });
            let id = asked(&heard);
            let reply = object(vec![("allow", Value::Bool(allow))]);
            let stray = Phone::Replied {
                phone: WEB,
                id: id + 50,
                reply: object(vec![("allow", Value::Bool(!allow))]),
            };
            screen.mirrors.heard(stray);
            screen.mirrors.heard(Phone::Replied {
                phone: WEB,
                id,
                reply,
            });
            asking.join().unwrap()
        });
        assert_eq!(answer, wanted);
        assert!(kinds(&heard).contains(&"answered".to_string()));
    }
}
