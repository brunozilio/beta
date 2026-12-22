use crate::board::Asked;
use crate::people::Person;
use crate::testing::{Folk, Scratch, environment, parsed};
use crate::value::text;
use crate::{Board, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::{Duration, Instant};

const PROGRAM: &str = r##"#!/bin/sh
[ "$1" = "title" ] || exec cat > /dev/null
printf '%s\n' "$*" >> "$DIR/line"
cat >> "$DIR/request"
[ -f "$DIR/broken" ] && echo "no model" >&2 && exit 1
[ -f "$DIR/hang" ] && exec sleep 60
while [ ! -f "$DIR/go" ]; do sleep 0.02; done
echo '{"type":"result","text":"\"Client list filter.\"","session":"t-1","usage":{"input":10,"output":5,"cost":0.25},"duration_ms":0,"priority":"'$(cat "$DIR/priority" 2>/dev/null)'"}'
"##;
const ASKED: &str = "The client list loses its filter when somebody comes back from a client. Keep the search, the order and the page";

struct Bench {
    folder: Scratch,
    board: Arc<Board>,
}

struct Ids;

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "a".repeat(length)
    }

    fn uuid(&self) -> String {
        "0000000e-0000-4000-8000-000000000000".to_string()
    }
}

fn bench(name: &str) -> Bench {
    let folder = Scratch::new(name);
    folder.write("bin/agent", PROGRAM);
    let mode = fs::Permissions::from_mode(0o755);
    fs::set_permissions(folder.0.join("bin/agent"), mode).unwrap();
    folder.write("home/config.json", r#"{"model":"a:one"}"#);
    let mut environment = environment();
    environment.push(("DIR".to_string(), folder.text()));
    let board = Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("bin/agent"),
        workspace: folder.0.clone(),
        environment,
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Ids),
        noted: Arc::new(|_, _, _| ()),
        people: Arc::new(Folk::with(&[("ana", Role::Admin)])),
    });
    Bench {
        folder,
        board: board.unwrap(),
    }
}

fn call(board: &Board, (line, body): (&str, &str)) -> Value {
    let (method, path) = line.split_once(' ').unwrap();
    let asked = Asked {
        method,
        path,
        query: "",
        body: body.as_bytes(),
    };
    let ana = Person {
        id: "ana".to_string(),
        name: "Ana".to_string(),
        role: Role::Admin,
        alone: false,
    };
    let reply = board.answer(&asked, &ana);
    assert_eq!(reply.status, 200);
    parsed(&String::from_utf8(reply.body).unwrap())
}

fn made(board: &Board, title: &str, description: &str) -> String {
    let body = format!(r#"{{"title":"{title}","description":"{description}"}}"#);
    let card = call(board, ("POST /api/cards", &body));
    text(&card, "id").to_string()
}

fn waited(ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(20), "never came");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn title(board: &Board, id: &str) -> String {
    board.flow.card(id).unwrap().text("title").to_string()
}

#[test]
fn a_task_appears_at_once_and_takes_the_small_model_s_title_when_it_is_ready() {
    let bench = bench("named");
    let id = made(&bench.board, ASKED, "");
    assert!(title(&bench.board, &id).ends_with('…'));
    bench.folder.write("go", "");
    waited(|| title(&bench.board, &id) == "Client list filter");
    let card = bench.board.flow.card(&id).unwrap();
    assert_eq!(card.text("description"), ASKED);
    let spent = card.0.get("spent").unwrap();
    assert_eq!(spent.get("cost").and_then(Value::as_f64), Some(0.25));
    assert_eq!(bench.folder.read("request"), ASKED);
    assert_eq!(bench.folder.read("line").trim(), "title --model a:one");
}

#[test]
fn a_title_edited_meanwhile_stays_and_a_typed_one_is_only_classified() {
    let bench = bench("edited");
    bench.folder.write("priority", "high");
    let id = made(&bench.board, ASKED, "");
    let line = format!("PATCH /api/cards/{id}");
    call(
        &bench.board,
        (&line, r#"{"title":"Mine","priority":"none"}"#),
    );
    bench.folder.write("go", "");
    waited(|| bench.board.flow.card(&id).unwrap().0.get("spent").is_some());
    let card = bench.board.flow.card(&id).unwrap();
    assert_eq!(card.text("title"), "Mine");
    assert_eq!(
        (card.text("priority"), card.text("priorityBy")),
        ("none", "hand")
    );
    bench.folder.write("request", "");
    let typed = made(&bench.board, "Client filter", "It loses the search");
    waited(|| {
        bench
            .board
            .flow
            .card(&typed)
            .unwrap()
            .is("priorityBy", "agent")
    });
    let card = bench.board.flow.card(&typed).unwrap();
    assert_eq!(
        (card.text("title"), card.text("priority")),
        ("Client filter", "high")
    );
    assert_eq!(
        bench.folder.read("request"),
        "Client filter\n\nIt loses the search"
    );
}

#[test]
fn a_short_request_is_classified_and_an_answer_nobody_offers_is_none() {
    let bench = bench("short");
    bench.folder.write("go", "");
    for (answer, priority, by) in [
        ("urgent", "urgent", "agent"),
        ("none", "none", ""),
        ("Critical; rm -rf", "none", ""),
        ("", "none", ""),
    ] {
        bench.folder.write("priority", answer);
        let id = made(&bench.board, "Checkout is down", "");
        waited(|| bench.board.flow.card(&id).unwrap().0.get("spent").is_some());
        let card = bench.board.flow.card(&id).unwrap();
        assert_eq!(card.text("title"), "Checkout is down");
        assert_eq!(
            (card.text("priority"), card.text("priorityBy")),
            (priority, by)
        );
        assert_eq!(bench.folder.read("request"), "Checkout is down");
        bench.folder.write("request", "");
    }
}

#[test]
fn a_model_that_fails_or_takes_too_long_leaves_the_provisional_title() {
    let bench = bench("silent");
    bench.folder.write("broken", "");
    let id = made(&bench.board, ASKED, "");
    waited(|| !bench.folder.read("request").is_empty());
    fs::remove_file(bench.folder.0.join("broken")).unwrap();
    bench.folder.write("hang", "");
    let start = Instant::now();
    bench.board.flow.retitled(&id, Duration::from_millis(300));
    assert!(start.elapsed() < Duration::from_secs(20));
    let card = bench.board.flow.card(&id).unwrap();
    assert!(card.text("title").ends_with('…'));
    assert_eq!(card.text("state"), "idle");
}
