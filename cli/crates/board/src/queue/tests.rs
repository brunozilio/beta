use super::placing::{Place, place};
use super::{HELD, QUEUED, Waiting};
use crate::board::Asked;
use crate::card::Card;
use crate::flow::Flow;
use crate::people::Person;
use crate::runner::{Heed, Runner, Turn};
use crate::store::Store;
use crate::testing::{Folk, Scratch, environment, parsed};
use crate::value::{list, set, string, text};
use crate::{Board, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const AGENT: &str = r##"#!/bin/sh
case "$1" in title | priority | kind) exec cat > /dev/null ;; esac
said() { printf '%s\n' "$1"; }
busy=0
said '{"type":"menu","entries":[]}'
echo "turn $2" >> "$LOG"
case "$2" in
  *zzhold*) busy=1 ;;
  *zzask*)
    busy=1
    said '{"type":"question","id":3,"questions":[{"header":"Pick","text":"Which?","choices":[{"label":"red"},{"label":"blue"}],"multi":false}]}' ;;
  *zzpermit*)
    busy=1
    said '{"type":"permission","id":4,"tool":"Bash","input":{"command":"ls"}}' ;;
  *) said '{"type":"done","ok":true}' ;;
esac
while IFS= read -r line; do
  case "$line" in
    *'"type":"interrupt"'*)
      echo "interrupt" >> "$LOG"
      if [ "$busy" = 1 ]; then
        busy=0
        said '{"type":"brief","text":"Interrupted · What should the agent do instead?"}'
        said '{"type":"result","text":"","duration_ms":8100}'
        said '{"type":"done","ok":true}'
      fi ;;
    *'"type":"message"'*)
      if [ "$busy" = 1 ]; then echo "unread" >> "$LOG"; continue; fi
      echo "turn $line" >> "$LOG"
      said '{"type":"done","ok":true}' ;;
  esac
done
"##;

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

struct Ids;

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "b".repeat(length)
    }

    fn uuid(&self) -> String {
        static COUNT: AtomicU64 = AtomicU64::new(1);
        let count = COUNT.fetch_add(1, Ordering::SeqCst);
        format!("{count:08x}-0000-4000-8000-00000000000b")
    }
}

fn opened(folder: &Scratch) -> Arc<Board> {
    folder.write("bin/agent", AGENT);
    let mode = fs::Permissions::from_mode(0o755);
    fs::set_permissions(folder.0.join("bin/agent"), mode).unwrap();
    let mut environment = environment();
    let log = folder.0.join("log").to_string_lossy().into_owned();
    environment.push(("LOG".to_string(), log));
    Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("bin/agent"),
        workspace: folder.0.clone(),
        environment,
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Ids),
        noted: Arc::new(|_, _, _| {}),
        people: Arc::new(Folk::with(&[("ana", Role::Admin)])),
    })
    .unwrap()
}

fn who(id: &str, role: Role) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_string(),
        role,
        alone: false,
    }
}

fn call(board: &Board, person: &Person, (line, body): (&str, &str)) -> (u16, Value) {
    let (method, path) = line.split_once(' ').unwrap();
    let body = crate::testing::modeled((method, path), body);
    let asked = Asked {
        method,
        path,
        query: "",
        body: body.as_bytes(),
    };
    let reply = board.answer(&asked, person);
    let body = String::from_utf8(reply.body).unwrap();
    (reply.status, parsed(&body))
}

fn ana() -> Person {
    who("ana", Role::Admin)
}

fn task(board: &Board) -> String {
    let made = call(board, &ana(), ("POST /api/cards", r#"{"title":"Tidy"}"#));
    text(&made.1, "id").to_string()
}

fn card(board: &Board, id: &str) -> Value {
    let (_, state) = call(board, &ana(), ("GET /api/state", ""));
    let cards = list(&state, "cards");
    cards
        .iter()
        .find(|card| text(card, "id") == id)
        .unwrap()
        .clone()
}

fn until(board: &Board, id: &str, ready: impl Fn(&Value) -> bool) -> Value {
    let start = Instant::now();
    loop {
        let found = card(board, id);
        if ready(&found) {
            return found;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{}",
            found.to_json()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn say(board: &Board, person: &Person, id: &str, body: &str) -> (u16, Value) {
    call(
        board,
        person,
        (&format!("POST /api/cards/{id}/message"), body),
    )
}

fn saying(words: &str) -> Waiting {
    Waiting::of(words, "", &ana())
}

fn queued(card: &Value) -> Vec<String> {
    let each = list(card, "queued").iter();
    each.map(|item| text(item, "text").to_string()).collect()
}

fn first(folder: &Scratch, word: &str) -> usize {
    folder.read("log").find(word).unwrap_or(usize::MAX)
}

fn working(folder: &Scratch, board: &Board, id: &str) {
    assert_eq!(say(board, &ana(), id, r#"{"text":"zzhold first"}"#).0, 200);
    until(board, id, |card| text(card, "state") == "running");
    waited(|| first(folder, "zzhold") < usize::MAX && board.flow.runner.alive(id));
}

fn kept(board: &Board, id: &str) -> usize {
    let shelf = crate::images::shelf(&board.flow.data, id);
    fs::read_dir(shelf).map_or(0, Iterator::count)
}

fn waited(ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_message_sent_while_the_agent_works_waits_and_goes_after_the_turn_in_order() {
    let folder = Scratch::new("queue-order");
    let board = opened(&folder);
    let id = task(&board);
    working(&folder, &board, &id);
    assert_eq!(say(&board, &ana(), &id, r#"{"text":"second"}"#).0, 200);
    say(&board, &ana(), &id, r#"{"text":"third"}"#);
    let found = card(&board, &id);
    assert_eq!(queued(&found), ["second", "third"]);
    let head = &list(&found, "queued")[0];
    assert_eq!(text(head.get("by").unwrap(), "name"), "ana");
    assert_eq!(first(&folder, "second"), usize::MAX);
    let line = format!("POST /api/cards/{id}/stop");
    assert_eq!(call(&board, &ana(), (&line, "")).0, 200);
    let held = until(&board, &id, |card| text(card, "state") == "idle");
    assert_eq!(queued(&held), ["second", "third"], "a stop keeps the queue");
    say(&board, &ana(), &id, r#"{"text":"again"}"#);
    until(&board, &id, |card| {
        queued(card).is_empty() && text(card, "state") == "idle"
    });
    let at = |word: &str| first(&folder, word);
    waited(|| at("third") < usize::MAX);
    assert!(at("again") < at("second") && at("second") < at("third"));
    board.stop();
}

#[test]
fn sending_a_queued_message_now_interrupts_the_turn_and_goes_before_the_others() {
    let folder = Scratch::new("queue-now");
    let board = opened(&folder);
    let id = task(&board);
    working(&folder, &board, &id);
    say(&board, &ana(), &id, r#"{"text":"later"}"#);
    say(&board, &ana(), &id, r#"{"text":"urgent"}"#);
    let found = card(&board, &id);
    let item = text(&list(&found, "queued")[1], "id").to_string();
    let line = format!("POST /api/cards/{id}/queued");
    let body = format!(r#"{{"item":"{item}"}}"#);
    assert_eq!(call(&board, &ana(), (&line, &body)).0, 200);
    until(&board, &id, |card| {
        queued(card).is_empty() && text(card, "state") == "idle"
    });
    let at = |word: &str| first(&folder, word);
    waited(|| at("later") < usize::MAX);
    assert!(at("urgent") < at("later"));
    assert!(folder.read("log").contains("interrupt"));
    assert_eq!(call(&board, &ana(), (&line, &body)).0, 404);
    board.stop();
}

fn asking(board: &Board, id: &str) {
    assert_eq!(say(board, &ana(), id, r#"{"text":"zzask first"}"#).0, 200);
    until(board, id, |card| text(card, "state") == "waiting");
}

fn told(card: &Value) -> Vec<(String, String)> {
    let told = |item: &Value| {
        let about = match text(item, "kind") {
            "user" => text(item, "text"),
            "ask" => text(item, "status"),
            "console" => text(item, "about"),
            _ => return None,
        };
        Some((text(item, "kind").to_string(), about.to_string()))
    };
    list(card, "items").iter().filter_map(told).collect()
}

fn after_the_cut(words: &str) -> Vec<(String, String)> {
    let each = [
        ("user", "zzask first"),
        ("ask", "expired"),
        ("console", "interrupted"),
        ("user", words),
    ];
    let each = each.iter();
    each.map(|(kind, about)| (kind.to_string(), about.to_string()))
        .collect()
}

#[test]
fn a_message_sent_while_a_question_waits_takes_its_place_and_is_read_at_once() {
    let folder = Scratch::new("queue-asking");
    let board = opened(&folder);
    let id = task(&board);
    asking(&board, &id);
    assert_eq!(say(&board, &ana(), &id, r#"{"text":"change it"}"#).0, 200);
    assert_eq!(say(&board, &ana(), &id, r#"{"text":"and that"}"#).0, 200);
    let done = until(&board, &id, |card| {
        text(card, "state") == "idle" && told(card).len() > 4
    });
    let mut wanted = after_the_cut("change it");
    wanted.push(("user".to_string(), "and that".to_string()));
    assert_eq!(told(&done), wanted, "in the order they were written");
    assert!(queued(&done).is_empty());
    waited(|| folder.read("log").contains("and that"));
    let log = folder.read("log");
    let turn = |words: &str| log.lines().position(|line| line.contains(words));
    assert!(turn("change it") < turn("and that"), "{log}");
    assert!(
        log.contains("change it") && !log.contains("unread"),
        "{log}"
    );
    board.stop();
}

struct Weighing {
    store: Store,
    begun: Mutex<Sender<()>>,
    allows: bool,
}

impl Heed for Weighing {
    fn asked(&self, id: &str, ask: &Value) -> bool {
        self.begun.lock().unwrap().send(()).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        if self.allows {
            let answered = |card: &mut Card| card.mark(text(ask, "id"), "answered", None);
            self.store.edit(id, answered);
        }
        self.allows
    }
}

fn asks_now(folder: &Scratch, flow: &Flow, (id, prompt): (&str, &str)) {
    let tree = folder.0.to_string_lossy().into_owned();
    flow.store.edit(id, |card| card.say("worktree", &tree));
    let turn = Turn {
        prompt: prompt.to_string(),
        mode: "default".to_string(),
        ..Turn::default()
    };
    flow.runner.send(id, &turn).unwrap();
}

fn asked(card: &Value) -> Vec<(&str, &str)> {
    let asks = list(card, "items").iter();
    let asks = asks.filter(|item| text(item, "kind") == "ask");
    asks.map(|ask| (text(ask, "ask"), text(ask, "status")))
        .collect()
}

fn sent_while_weighed(prompt: &str, allows: bool) -> (Value, String) {
    let folder = Scratch::new(&format!("queue-weighed-{prompt}-{allows}"));
    let board = opened(&folder);
    let id = task(&board);
    let (store, runner) = (board.flow.store.clone(), &board.flow.runner);
    let flow = Flow {
        runner: Runner::new(store.clone(), runner.program(), runner.programs.clone()),
        ..Flow::clone(&board.flow)
    };
    let (begun, begins) = channel();
    let begun = Mutex::new(begun);
    let heed: Arc<dyn Heed> = Arc::new(Weighing {
        store,
        begun,
        allows,
    });
    flow.runner.heeded_by(Arc::downgrade(&heed));
    asks_now(&folder, &flow, (&id, prompt));
    begins.recv_timeout(Duration::from_secs(20)).unwrap();
    flow.queues(&id, saying("change it")).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let found = (card(&board, &id), folder.read("log"));
    flow.runner.stop();
    board.stop();
    found
}

#[test]
fn a_message_sent_while_a_question_or_a_permission_is_being_recorded_takes_its_place() {
    for (prompt, kind) in [("zzask", "question"), ("zzpermit", "permission")] {
        let (found, log) = sent_while_weighed(prompt, false);
        assert_eq!(asked(&found), [(kind, "expired")]);
        assert!(log.contains("interrupt"), "{log}");
        assert_eq!(queued(&found), ["change it"]);
    }
}

#[test]
fn a_message_sent_while_the_board_answers_a_permission_by_itself_waits_for_the_turn() {
    let (found, log) = sent_while_weighed("zzpermit", true);
    assert_eq!(asked(&found), [("permission", "answered")]);
    assert!(!log.contains("interrupt"), "{log}");
    assert_eq!(text(&found, "state"), "running");
    assert_eq!(queued(&found), ["change it"]);
}

#[test]
fn a_question_of_an_agent_that_just_started_waits_for_the_send_that_did_not_see_it_alive() {
    let folder = Scratch::new("queue-started");
    let board = opened(&folder);
    let id = task(&board);
    let runner = &board.flow.runner;
    runner.sending.alone(&id, || {
        assert!(!runner.alive(&id));
        asks_now(&folder, &board.flow, (&id, "zzask"));
        waited(|| first(&folder, "zzask") < usize::MAX);
        std::thread::sleep(Duration::from_millis(200));
        let found = card(&board, &id);
        assert_eq!(text(&found, "state"), "running");
        assert!(told(&found).is_empty(), "{:?}", told(&found));
    });
    until(&board, &id, |card| text(card, "state") == "waiting");
    board.stop();
}

#[test]
fn a_message_goes_behind_what_a_turn_that_just_ended_left_in_the_queue() {
    let placed = |state: &str, left: &str, held: bool| {
        let mut card = Card(parsed(&format!(r#"{{"state":"{state}","queued":{left}}}"#)));
        card.set(HELD, Value::Bool(held));
        place(&card, true)
    };
    let left = r#"[{"id":"a","text":"first"}]"#;
    assert_eq!(placed("idle", left, false), Place::Behind);
    assert_eq!(placed("idle", left, true), Place::Straight);
    assert_eq!(placed("idle", "[]", false), Place::Straight);
    assert_eq!(placed("failed", left, false), Place::Straight);
    assert_eq!(placed("running", left, false), Place::Last);
}

#[test]
fn a_question_that_opens_while_a_message_arrives_never_lets_it_past_the_queue() {
    let folder = Scratch::new("queue-race");
    let board = opened(&folder);
    let id = task(&board);
    asking(&board, &id);
    let over = AtomicBool::new(false);
    let missed = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !over.load(Ordering::Relaxed) {
                for state in ["running", "waiting"] {
                    board.flow.store.edit(&id, |card| card.say("state", state));
                }
            }
        });
        let missed = (0..20_000).filter(|_| {
            let placed = board.flow.placed(&id, Value::Null);
            board.flow.store.edit(&id, |card: &mut Card| {
                card.set(QUEUED, Value::Array(Vec::new()));
                card.items_with(|items| {
                    let asks = items.iter_mut().filter(|item| text(item, "kind") == "ask");
                    asks.for_each(|ask| set(ask, "status", string("pending")));
                });
            });
            placed == Ok(Place::Straight)
        });
        let missed = missed.count();
        over.store(true, Ordering::Relaxed);
        missed
    });
    assert_eq!(missed, 0);
    board.stop();
}

#[test]
fn a_message_in_place_of_an_answer_is_never_shown_queued_with_the_question_still_open() {
    let folder = Scratch::new("queue-shown");
    let board = opened(&folder);
    let id = task(&board);
    asking(&board, &id);
    let events = board.listeners.listen();
    assert_eq!(say(&board, &ana(), &id, r#"{"text":"change it"}"#).0, 200);
    let shown = events.try_iter().find(|card| !queued(card).is_empty());
    let shown = shown.unwrap();
    assert_eq!(text(&shown, "state"), "running", "nothing left to undo it");
    assert!(told(&shown).contains(&("ask".to_string(), "expired".to_string())));
    waited(|| folder.read("log").contains("interrupt"));
    board.stop();
}

#[test]
fn placing_a_message_that_goes_straight_shows_nothing_and_a_queued_one_is_shown() {
    let folder = Scratch::new("queue-silent");
    let board = opened(&folder);
    let id = task(&board);
    let touched = |state: &str| {
        let aged = |card: &mut Card| {
            card.say("state", state);
            card.set("updatedAt", Value::Number(1.0));
        };
        board.flow.store.edit(&id, aged);
        let place = board.flow.placed(&id, Value::Null).unwrap();
        (place, board.flow.store.get(&id).unwrap().updated() > 1.0)
    };
    assert_eq!(touched("idle"), (Place::Straight, false));
    assert_eq!(touched("running"), (Place::Last, true));
    board.stop();
}

#[test]
fn sending_a_queued_message_now_does_not_leave_it_behind_a_question() {
    let folder = Scratch::new("queue-now-asking");
    let board = opened(&folder);
    let id = task(&board);
    asking(&board, &id);
    board.flow.enqueue(&id, &saying("from the queue")).unwrap();
    let found = card(&board, &id);
    assert_eq!(
        text(&found, "state"),
        "waiting",
        "the queue alone asks nothing"
    );
    let item = text(&list(&found, "queued")[0], "id").to_string();
    let line = format!("POST /api/cards/{id}/queued");
    let body = format!(r#"{{"item":"{item}"}}"#);
    assert_eq!(call(&board, &ana(), (&line, &body)).0, 200);
    let done = until(&board, &id, |card| {
        text(card, "state") == "idle" && told(card).len() > 3
    });
    assert_eq!(told(&done), after_the_cut("from the queue"));
    assert!(!folder.read("log").contains("unread"));
    board.stop();
}

#[test]
fn a_message_sent_again_after_its_answer_was_lost_is_heard_once() {
    let folder = Scratch::new("queue-twice");
    let board = opened(&folder);
    let id = task(&board);
    working(&folder, &board, &id);
    let body = r#"{"text":"once","id":"aa-1"}"#;
    assert_eq!(say(&board, &ana(), &id, body).0, 200);
    let (status, told) = say(&board, &ana(), &id, body);
    assert_eq!((status, queued(&told)), (200, vec!["once".to_string()]));
    let interrupt = format!("POST /api/cards/{id}/stop");
    call(&board, &ana(), (&interrupt, ""));
    until(&board, &id, |card| text(card, "state") == "idle");
    say(&board, &ana(), &id, r#"{"text":"again"}"#);
    until(&board, &id, |card| {
        queued(card).is_empty() && text(card, "state") == "idle"
    });
    let (_, told) = say(&board, &ana(), &id, body);
    let heard = list(&told, "items").iter();
    let heard = heard.filter(|item| text(item, "text") == "once");
    assert_eq!((heard.count(), queued(&told).len()), (1, 0));
    let odd = r#"{"text":"odd","id":"a b"}"#;
    assert_eq!(say(&board, &ana(), &id, odd).0, 400);
    board.stop();
}

#[test]
fn a_message_sent_twice_at_the_same_time_is_kept_once() {
    for works in [true, false] {
        let folder = Scratch::new(&format!("queue-both-{works}"));
        let board = opened(&folder);
        let id = task(&board);
        if works {
            working(&folder, &board, &id);
        }
        let body = format!(r#"{{"text":"once","id":"aa-1","images":["{PNG}"]}}"#);
        let send = || say(&board, &ana(), &id, &body).0;
        std::thread::scope(|scope| {
            let both = board.flow.runner.sending.alone(&id, || {
                let both = [scope.spawn(send), scope.spawn(send)];
                std::thread::sleep(Duration::from_millis(300));
                both
            });
            assert_eq!(both.map(|sent| sent.join().unwrap()), [200, 200]);
        });
        let found = card(&board, &id);
        let all = ["items", "queued"].map(|name| list(&found, name));
        let once = all.concat();
        let once = once.iter().filter(|item| text(item, "text") == "once");
        let names: Vec<&Value> = once.flat_map(|item| list(item, "images")).collect();
        assert_eq!(names.len(), 1, "working: {works}");
        assert_eq!(kept(&board, &id), 1, "working: {works}");
        board.stop();
    }
}

#[test]
fn a_removed_message_comes_back_with_its_pictures_and_never_reaches_the_agent() {
    let folder = Scratch::new("queue-remove");
    let board = opened(&folder);
    let id = task(&board);
    working(&folder, &board, &id);
    let body = format!(r#"{{"text":"look at this","images":["{PNG}"]}}"#);
    say(&board, &ana(), &id, &body);
    let found = card(&board, &id);
    let entry = &list(&found, "queued")[0];
    assert_eq!(list(entry, "images").len(), 1);
    let item = text(entry, "id").to_string();
    let line = format!("DELETE /api/cards/{id}/queued");
    let (status, taken) = call(&board, &ana(), (&line, &format!(r#"{{"item":"{item}"}}"#)));
    assert_eq!(status, 200);
    let removed = taken.get("removed").unwrap();
    assert_eq!(text(removed, "text"), "look at this");
    let picture = &list(removed, "images")[0];
    assert_eq!(
        (text(picture, "type"), text(picture, "data")),
        ("image/png", PNG)
    );
    assert!(queued(&card(&board, &id)).is_empty());
    let interrupt = format!("POST /api/cards/{id}/stop");
    call(&board, &ana(), (&interrupt, ""));
    until(&board, &id, |card| text(card, "state") == "idle");
    assert!(!folder.read("log").contains("look at this"));
    board.stop();
}

#[test]
fn the_queue_refuses_a_viewer_an_unknown_message_and_one_too_many() {
    let folder = Scratch::new("queue-refuse");
    let board = opened(&folder);
    let id = task(&board);
    working(&folder, &board, &id);
    let line = format!("POST /api/cards/{id}/queued");
    let viewer = who("bia", Role::Viewer);
    assert_eq!(call(&board, &viewer, (&line, r#"{"item":"x"}"#)).0, 403);
    assert_eq!(call(&board, &ana(), (&line, r#"{"item":""}"#)).0, 400);
    assert_eq!(call(&board, &ana(), (&line, r#"{"item":"nobody"}"#)).0, 404);
    for count in 0..20 {
        let body = format!(r#"{{"text":"note {count}"}}"#);
        assert_eq!(say(&board, &ana(), &id, &body).0, 200);
    }
    let more = format!(r#"{{"text":"one more","images":["{PNG}"]}}"#);
    let (status, refused) = say(&board, &ana(), &id, &more);
    assert_eq!(kept(&board, &id), 0);
    assert_eq!(status, 400);
    assert!(text(&refused, "error").contains("already queued"));
    board.stop();
}

#[test]
fn a_message_goes_straight_to_the_agent_when_it_is_not_working() {
    let folder = Scratch::new("queue-straight");
    let board = opened(&folder);
    let id = task(&board);
    say(&board, &ana(), &id, r#"{"text":"hello"}"#);
    assert!(queued(&card(&board, &id)).is_empty());
    waited(|| first(&folder, "hello") < usize::MAX);
    board.stop();
}

#[test]
fn each_message_in_the_timeline_names_the_person_who_wrote_it_queued_or_not() {
    let folder = Scratch::new("queue-by");
    let board = opened(&folder);
    let id = task(&board);
    working(&folder, &board, &id);
    let rui = who("rui", Role::Operator);
    let given = |to: Value| board.flow.store.edit(&id, |card| card.set("owner", to));
    given(Value::Null);
    say(&board, &rui, &id, r#"{"text":"from rui"}"#);
    given(Value::Null);
    let line = format!("POST /api/cards/{id}/stop");
    call(&board, &ana(), (&line, ""));
    until(&board, &id, |card| text(card, "state") == "idle");
    say(&board, &ana(), &id, r#"{"text":"from ana"}"#);
    let done = until(&board, &id, |card| {
        let told = |words| {
            list(card, "items")
                .iter()
                .any(|item| text(item, "text") == words)
        };
        let all = told("from rui") && told("from ana");
        all && queued(card).is_empty() && text(card, "state") == "idle"
    });
    let writer = |words: &str| {
        let items = list(&done, "items");
        let said = items.iter().find(|item| text(item, "text") == words);
        text(said.unwrap().get("by").unwrap(), "id").to_string()
    };
    assert_eq!(writer("zzhold first"), "ana");
    assert_eq!(writer("from ana"), "ana");
    assert_eq!(writer("from rui"), "rui");
    board.stop();
}
