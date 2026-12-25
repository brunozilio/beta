use crate::board::Asked;
use crate::card::Card;
use crate::people::Person;
use crate::testing::{Folk, Scratch, environment, parsed};
use crate::value::{string, text};
use crate::{Board, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::{Duration, Instant};

const PROGRAM: &str = r##"#!/bin/sh
case "$1" in title | priority) ;; *) exec cat > /dev/null ;; esac
printf '%s\n' "$*" >> "$DIR/line"
cat > "$DIR/given.$1"
echo "$1" >> "$DIR/calls"
[ -f "$DIR/broken.$1" ] && echo "no model" >&2 && exit 1
[ -f "$DIR/hang" ] && exec sleep 60
while [ ! -f "$DIR/go" ]; do sleep 0.02; done
case "$1" in
  title) echo '{"type":"result","text":"\"'"$(cat "$DIR/named" 2>/dev/null || echo "Client list filter.")"'\"","session":"t-'$$'","usage":{"input":10,"output":5,"cost":0.25},"duration_ms":0}' ;;
  priority) echo '{"type":"result","text":"","session":"p-'$$'","usage":{"input":4,"output":1,"cost":0.5},"duration_ms":0,"priority":"'$(cat "$DIR/priority" 2>/dev/null)'","taskType":"'$(cat "$DIR/type" 2>/dev/null)'"}' ;;
esac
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
    let body = crate::testing::modeled((method, path), body);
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

fn rested(board: &Board) {
    waited(|| board.working() == 0);
}

fn given(bench: &Bench, verb: &str, name: &str) -> String {
    let said = parsed(&bench.folder.read(&format!("given.{verb}")));
    text(&said, name).to_string()
}

fn cost(board: &Board, id: &str) -> Option<f64> {
    let card = board.flow.card(id).unwrap();
    card.0.get("spent")?.get("cost")?.as_f64()
}

#[test]
fn a_task_appears_at_once_and_takes_the_small_model_s_title_when_it_is_ready() {
    let bench = bench("named");
    let id = made(&bench.board, ASKED, "");
    assert!(title(&bench.board, &id).ends_with('…'));
    bench.folder.write("go", "");
    waited(|| title(&bench.board, &id) == "Client list filter");
    rested(&bench.board);
    let card = bench.board.flow.card(&id).unwrap();
    assert_eq!(card.text("description"), ASKED);
    assert_eq!(cost(&bench.board, &id), Some(0.75));
    for verb in ["title", "priority"] {
        assert_eq!(given(&bench, verb, "person"), ASKED);
        assert_eq!(given(&bench, verb, "agent"), "");
    }
    assert_eq!(
        bench.folder.read("line"),
        ["title", "priority"]
            .map(|verb| {
                format!("{verb} --model a:one --setting small_model= --setting small_effort=low\n")
            })
            .concat()
    );
}

#[test]
fn a_title_and_a_priority_are_two_calls_and_either_may_fail_alone() {
    let bench = bench("apart");
    bench.folder.write("go", "");
    bench.folder.write("priority", "high");
    let both = |id: &str| {
        let card = bench.board.flow.card(id).unwrap();
        let named = card.text("title") == "Client list filter";
        (named, card.text("priority").to_string())
    };
    bench.folder.write("broken.title", "");
    let id = made(&bench.board, ASKED, "");
    rested(&bench.board);
    assert_eq!(both(&id), (false, "high".to_string()));
    assert_eq!(cost(&bench.board, &id), Some(0.5));
    fs::remove_file(bench.folder.0.join("broken.title")).unwrap();
    bench.folder.write("broken.priority", "");
    let id = made(&bench.board, ASKED, "");
    rested(&bench.board);
    assert_eq!(both(&id), (true, "medium".to_string()));
    assert_eq!(cost(&bench.board, &id), Some(0.25));
}

#[test]
fn the_priority_s_call_brings_the_type_too_and_each_counts_without_the_other() {
    let bench = bench("typed");
    bench.folder.write("go", "");
    for (priority, sort, kept) in [
        ("high", "bug", ["high", "agent", "bug", "agent"]),
        ("low", "", ["low", "agent", "", ""]),
        ("", "Feature", ["medium", "", "feature", "agent"]),
        ("none", "epic; rm -rf", ["medium", "", "", ""]),
    ] {
        bench.folder.write("priority", priority);
        bench.folder.write("type", sort);
        bench.folder.write("calls", "");
        let id = made(&bench.board, "Checkout is down", "");
        rested(&bench.board);
        let card = bench.board.flow.card(&id).unwrap();
        let fields = ["priority", "priorityBy", "taskType", "taskTypeBy"];
        assert_eq!(fields.map(|name| card.text(name)), kept);
        assert_eq!(bench.folder.read("calls"), "priority\n");
    }
}

#[test]
fn a_task_has_no_priority_only_while_the_model_thinks() {
    let bench = bench("thinking");
    let id = made(&bench.board, "Checkout is down", "");
    waited(|| bench.folder.0.join("calls").exists());
    let read = || {
        let card = bench.board.flow.card(&id).unwrap();
        ["priority", "priorityBy"].map(|name| card.text(name).to_string())
    };
    assert_eq!(read(), ["", ""]);
    let flow = &bench.board.flow;
    flow.repaid(&id, (crate::owing::TITLE, "another"));
    assert_eq!(read(), ["", ""]);
    bench.folder.write("go", "");
    rested(&bench.board);
    assert_eq!(read(), ["medium", ""]);
}

#[test]
fn a_type_chosen_by_hand_while_the_model_thinks_stays() {
    let bench = bench("typing");
    bench.folder.write("priority", "high");
    bench.folder.write("type", "bug");
    let id = made(&bench.board, "Checkout is down", "");
    let line = format!("PATCH /api/cards/{id}");
    call(&bench.board, (&line, r#"{"taskType":"feature"}"#));
    bench.folder.write("go", "");
    rested(&bench.board);
    let card = bench.board.flow.card(&id).unwrap();
    let fields = ["priority", "taskType", "taskTypeBy"];
    assert_eq!(
        fields.map(|name| card.text(name)),
        ["high", "feature", "hand"]
    );
}

#[test]
fn a_title_is_asked_with_the_names_of_the_project_and_its_repositories() {
    let bench = bench("context");
    bench.folder.write("go", "");
    fs::create_dir_all(bench.folder.0.join("shop-web/.git")).unwrap();
    let folder = format!("{}/shop-web", bench.folder.text());
    let body = format!(r#"{{"name":"Shop","folders":["{folder}"]}}"#);
    let project = call(&bench.board, ("POST /api/projects", &body));
    let project = text(&project, "id");
    let body = format!(r#"{{"title":"{ASKED}","project":"{project}"}}"#);
    call(&bench.board, ("POST /api/cards", &body));
    rested(&bench.board);
    assert_eq!(given(&bench, "title", "project"), "Shop");
    let said = bench.folder.read("given.title");
    assert!(said.contains(r#""repositories":["shop-web"]"#), "{said}");
    assert!(!bench.folder.read("given.priority").contains("Shop"));
}

#[test]
fn a_short_request_with_no_title_of_its_own_is_named_too() {
    let bench = bench("raw");
    bench.folder.write("go", "");
    let id = made(&bench.board, "", "REMOVE THIS WORD NOW..");
    rested(&bench.board);
    let card = bench.board.flow.card(&id).unwrap();
    assert_eq!(card.text("title"), "Client list filter");
    assert_eq!(card.text("description"), "REMOVE THIS WORD NOW..");
}

#[test]
fn a_task_never_takes_the_title_another_one_of_its_squad_has() {
    let bench = bench("taken");
    let other = |id: &str, title: &str, owner: &str| {
        let owner = parsed(&format!(r#"{{"id":"{owner}","name":"","role":"admin"}}"#));
        let fields = vec![("title", string(title)), ("owner", owner)];
        bench.board.flow.store.add(Card::blank(id, fields), false);
    };
    other("a", "client list filter", "ana");
    other("b", "Their own task", "bia");
    bench.folder.write("go", "");
    let id = made(&bench.board, ASKED, "");
    rested(&bench.board);
    assert!(title(&bench.board, &id).ends_with('…'));
    let said = bench.folder.read("given.title");
    assert!(said.contains(r#""taken":["client list filter"]"#), "{said}");
    bench.folder.write("named", "Filter lost on return");
    tells(&bench, &id, "# Client list filter");
    assert_eq!(title(&bench.board, &id), "Filter lost on return");
}

fn tells(bench: &Bench, id: &str, plan: &str) {
    bench.board.flow.store.change(id, |card| {
        card.say("plan", plan);
        crate::titles::planned(card, crate::outline::planned(plan));
    });
    bench.board.flow.understood(id);
    rested(&bench.board);
}

#[test]
fn a_task_is_named_once_more_from_the_first_plan_and_never_again() {
    let bench = bench("understood");
    bench.folder.write("go", "");
    let id = made(&bench.board, ASKED, "");
    rested(&bench.board);
    bench.folder.write("named", "Kept list filter");
    bench.board.flow.understood(&id);
    rested(&bench.board);
    assert_eq!(title(&bench.board, &id), "Client list filter");
    tells(&bench, &id, "# The filter that stays");
    assert_eq!(title(&bench.board, &id), "Kept list filter");
    assert_eq!(given(&bench, "title", "person"), ASKED);
    assert_eq!(given(&bench, "title", "agent"), "# The filter that stays");
    assert_eq!(cost(&bench.board, &id), Some(1.0));
    bench.folder.write("named", "Another name");
    tells(&bench, &id, "# Something else");
    assert_eq!(title(&bench.board, &id), "Kept list filter");
    assert_eq!(bench.folder.read("calls"), "title\npriority\ntitle\n");
}

#[test]
fn a_title_the_person_typed_or_edited_is_never_named_from_the_plan() {
    let bench = bench("typed");
    bench.folder.write("go", "");
    let typed = made(&bench.board, "Client filter", "");
    rested(&bench.board);
    bench.folder.write("calls", "");
    tells(&bench, &typed, "# The plan of it");
    assert_eq!(title(&bench.board, &typed), "Client filter");
    assert_eq!(bench.folder.read("calls"), "");
    let edited = made(&bench.board, ASKED, "");
    rested(&bench.board);
    let line = format!("PATCH /api/cards/{edited}");
    call(&bench.board, (&line, r#"{"title":"Mine"}"#));
    bench.folder.write("calls", "");
    tells(&bench, &edited, "# The plan of it");
    assert_eq!(title(&bench.board, &edited), "Mine");
    assert_eq!(bench.folder.read("calls"), "");
}

#[test]
fn a_title_edited_meanwhile_stays_and_a_typed_one_is_only_classified() {
    let bench = bench("edited");
    bench.folder.write("priority", "high");
    let id = made(&bench.board, ASKED, "");
    let line = format!("PATCH /api/cards/{id}");
    call(
        &bench.board,
        (&line, r#"{"title":"Mine","priority":"low"}"#),
    );
    bench.folder.write("go", "");
    rested(&bench.board);
    let card = bench.board.flow.card(&id).unwrap();
    assert_eq!(card.text("title"), "Mine");
    assert_eq!(
        (card.text("priority"), card.text("priorityBy")),
        ("low", "hand")
    );
    bench.folder.write("calls", "");
    let typed = made(&bench.board, "Client filter", "It loses the search");
    rested(&bench.board);
    let card = bench.board.flow.card(&typed).unwrap();
    assert_eq!(
        (card.text("title"), card.text("priority")),
        ("Client filter", "high")
    );
    assert_eq!(
        given(&bench, "priority", "person"),
        "Client filter\n\nIt loses the search"
    );
    assert_eq!(bench.folder.read("calls"), "priority\n");
}

#[test]
fn a_short_request_is_classified_and_an_answer_nobody_offers_is_medium() {
    let bench = bench("short");
    bench.folder.write("go", "");
    for (answer, priority, by) in [
        ("urgent", "urgent", "agent"),
        ("medium", "medium", "agent"),
        ("none", "medium", ""),
        ("Critical; rm -rf", "medium", ""),
        ("", "medium", ""),
    ] {
        bench.folder.write("priority", answer);
        let id = made(&bench.board, "Checkout is down", "");
        rested(&bench.board);
        let card = bench.board.flow.card(&id).unwrap();
        assert_eq!(card.text("title"), "Checkout is down");
        assert_eq!(
            (card.text("priority"), card.text("priorityBy")),
            (priority, by)
        );
        assert_eq!(given(&bench, "priority", "person"), "Checkout is down");
    }
}

#[test]
fn a_model_that_fails_or_takes_too_long_leaves_the_provisional_title() {
    let bench = bench("silent");
    for verb in ["title", "priority"] {
        bench.folder.write(&format!("broken.{verb}"), "");
    }
    let id = made(&bench.board, ASKED, "");
    rested(&bench.board);
    fs::remove_file(bench.folder.0.join("broken.title")).unwrap();
    bench.folder.write("hang", "");
    let start = Instant::now();
    let card = bench.board.flow.card(&id).unwrap();
    let short = Duration::from_millis(300);
    bench.board.flow.renamed(&card, ("", short));
    assert!(start.elapsed() < Duration::from_secs(20));
    let card = bench.board.flow.card(&id).unwrap();
    assert!(card.text("title").ends_with('…'));
    assert_eq!(card.text("state"), "idle");
}
