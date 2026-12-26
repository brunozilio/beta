use super::{BUILD, LANES, Limits, PLAN, REVIEW, left, placed, queued, seated};
use crate::board::Asked;
use crate::card::Card;
use crate::people::Person;
use crate::testing::{Folk, Scratch, environment, parsed};
use crate::value::{list, text, whole};
use crate::{Board, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const AGENT: &str = r##"#!/bin/sh
case "$1" in title | priority | kind) exec cat > /dev/null ;; esac
said() { printf '%s\n' "$1"; }
said '{"type":"menu","entries":[]}'
said '{"type":"session","session":"s-1"}'
[ -n "$2" ] && echo "turn $2" | tr '\n' ' ' >> "$LOG" && echo >> "$LOG"
case "$2" in
  "") ;;
  *"The plan is approved"* | *hold*) ;;
  *quiz*) said '{"type":"permission","id":2,"tool":"Bash","input":{"command":"ls"}}' ;;
  *) said '{"type":"review","id":1,"pages":[{"name":"Plan","text":"# The plan"}]}' ;;
esac
while IFS= read -r line; do
  echo "line $line" >> "$LOG"
  case "$line" in
    *'"type":"interrupt"'*) if [ -f "$LOG.fine" ]; then said '{"type":"done","ok":true}'; else said '{"type":"done","ok":false}'; fi ;;
    *'"type":"message"'*quiz*) said '{"type":"permission","id":2,"tool":"Bash","input":{"command":"ls"}}' ;;
    *'"type":"message"'*quick*) said '{"type":"done","ok":true}' ;;
  esac
done
"##;

struct Ids;

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "c".repeat(length)
    }

    fn uuid(&self) -> String {
        static COUNT: AtomicU64 = AtomicU64::new(1);
        let count = COUNT.fetch_add(1, Ordering::SeqCst);
        format!("{count:08x}-0000-4000-8000-00000000000c")
    }
}

pub(crate) fn opened(folder: &Scratch) -> Arc<Board> {
    folder.write("bin/agent", AGENT);
    let mode = fs::Permissions::from_mode(0o755);
    fs::set_permissions(folder.0.join("bin/agent"), mode).unwrap();
    let mut environment = environment();
    environment.push(("LOG".to_string(), format!("{}/log", folder.text())));
    let acts = folder.0.join("acts");
    Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("bin/agent"),
        workspace: folder.0.clone(),
        environment,
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Ids),
        noted: Arc::new(move |who, did, fields| {
            let before = fs::read_to_string(&acts).unwrap_or_default();
            let line = format!("{before}{} {did} {fields:?}\n", who.id);
            fs::write(&acts, line).unwrap();
        }),
        people: Arc::new(Folk::with(&[("ana", Role::Admin)])),
    })
    .unwrap()
}

pub(crate) fn who(id: &str, role: Role) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_string(),
        role,
        alone: false,
    }
}

pub(crate) fn asked(board: &Board, person: &Person, (line, body): (&str, &str)) -> (u16, Value) {
    let (method, path) = line.split_once(' ').unwrap();
    let body = crate::testing::modeled((method, path), body);
    let body = crate::testing::read_from(board, path, &body);
    let asked = Asked {
        method,
        path,
        query: "",
        body: body.as_bytes(),
    };
    let reply = board.answer(&asked, person);
    (
        reply.status,
        parsed(&String::from_utf8(reply.body).unwrap()),
    )
}

pub(crate) fn call(board: &Board, line: &str, body: &str) -> Value {
    let (status, told) = asked(board, &who("ana", Role::Admin), (line, body));
    assert_eq!(status, 200, "{line} {}", told.to_json());
    told
}

pub(crate) fn limit(board: &Board, lane: &str, limit: usize) {
    let body = format!(r#"{{"lane":"{lane}","limit":{limit}}}"#);
    call(board, "PUT /api/server", &body);
}

pub(crate) fn crowded(board: &Board) -> String {
    limit(board, BUILD, 1);
    let made = call(board, "POST /api/cards", r#"{"title":"Holds the place"}"#);
    let id = text(&made, "id").to_string();
    let held = parsed(r#"{"text":"","images":[],"lane":"working"}"#);
    let store = &board.flow.store;
    store.change(&id, |card| card.set("starting", held));
    id
}

pub(crate) fn emptied(board: &Board, holder: &str) {
    let store = &board.flow.store;
    store.change(holder, |card| card.set("starting", Value::Null));
    board.flow.admits();
}

pub(crate) fn on(board: &Board, id: &str, action: &str, body: &str) -> Value {
    call(board, &format!("POST /api/cards/{id}/{action}"), body)
}

pub(crate) fn card(board: &Board, id: &str) -> Value {
    board.flow.store.get(id).unwrap().0
}

pub(crate) fn until(board: &Board, id: &str, ready: impl Fn(&Value) -> bool) -> Value {
    let start = Instant::now();
    loop {
        let found = card(board, id);
        let on = text(&found, "state") != "running" || board.flow.runner.alive(id);
        if on && ready(&found) {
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

pub(crate) fn is<'a>(state: &'a str) -> impl Fn(&Value) -> bool + 'a {
    move |card| {
        text(card, "state") == state && card.get("starting").is_none_or(|s| *s == Value::Null)
    }
}

pub(crate) fn at(place: i64) -> impl Fn(&Value) -> bool {
    move |card| {
        let lane = card.get("lane").unwrap_or(&Value::Null);
        whole(lane, "place") == Some(place) && text(card, "state") == "idle"
    }
}

pub(crate) fn task(board: &Board, title: &str) -> String {
    let body = format!(r#"{{"title":"{title}","start":true}}"#);
    text(&call(board, "POST /api/cards", &body), "id").to_string()
}

fn planned(board: &Board, title: &str) -> String {
    let id = task(board, title);
    until(board, &id, is("waiting"));
    id
}

fn accept(board: &Board, id: &str) {
    on(board, id, "plan", r#"{"choice":"accept"}"#);
}

pub(crate) fn logged(folder: &Scratch, words: &str) {
    let start = Instant::now();
    while !folder.read("log").contains(words) {
        assert!(start.elapsed() < Duration::from_secs(20), "{words}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn turns(folder: &Scratch) -> usize {
    let log = folder.read("log");
    log.lines().filter(|line| line.starts_with("turn ")).count()
}

#[test]
fn an_accepted_plan_waits_while_build_is_full_and_starts_by_itself_in_order_of_arrival() {
    let folder = Scratch::new("lanes-order");
    let board = opened(&folder);
    limit(&board, BUILD, 1);
    let all = ["One", "Two", "Three"].map(|title| planned(&board, title));
    for id in &all {
        accept(&board, id);
    }
    until(&board, &all[0], is("running"));
    let second = until(&board, &all[1], at(1));
    until(&board, &all[2], at(2));
    assert_eq!(text(&second, "column"), "working");
    assert_eq!(text(&second, "planState"), "accepted");
    let lanes = call(&board, "GET /api/state", "");
    let build = lanes.get("lanes").and_then(|lanes| lanes.get("working"));
    assert_eq!(
        build.unwrap().to_json(),
        r#"{"limit":1,"busy":1,"paused":false}"#
    );
    assert_eq!(board.working(), 1);
    on(&board, &all[0], "stop", "{}");
    until(&board, &all[1], is("running"));
    until(&board, &all[2], at(1));
    logged(&folder, "The plan is approved");
}

#[test]
fn a_task_in_the_queue_survives_the_server_and_starts_once_it_opens_again() {
    let folder = Scratch::new("lanes-restart");
    let ids = {
        let board = opened(&folder);
        limit(&board, BUILD, 1);
        let ids = ["One", "Two"].map(|title| planned(&board, title));
        ids.iter().for_each(|id| accept(&board, id));
        until(&board, &ids[1], at(1));
        board.stop();
        ids
    };
    let board = opened(&folder);
    until(&board, &ids[0], |card| {
        let mut items = list(card, "items").iter();
        items.any(|item| text(item, "about") == "restart")
    });
    let second = until(&board, &ids[1], is("running"));
    assert_eq!(text(&second, "column"), "working");
    logged(&folder, "The plan is approved");
}

#[test]
fn an_agent_that_waits_for_a_person_frees_its_place_and_carries_on_once_answered() {
    let folder = Scratch::new("lanes-asks");
    let board = opened(&folder);
    limit(&board, PLAN, 1);
    let asks = task(&board, "quiz");
    until(&board, &asks, is("waiting"));
    let next = task(&board, "hold");
    until(&board, &next, is("running"));
    on(&board, &asks, "answer", r#"{"asked":2,"choice":"yes"}"#);
    until(&board, &asks, is("running"));
    let third = task(&board, "hold on");
    until(&board, &third, at(1));
    limit(&board, PLAN, 1);
    assert_eq!(text(&card(&board, &next), "state"), "running");
    limit(&board, PLAN, 0);
    until(&board, &third, is("running"));
}

#[test]
fn a_message_a_retry_and_a_drag_wait_in_the_same_queue_and_keep_what_was_said() {
    let folder = Scratch::new("lanes-ways");
    let board = opened(&folder);
    limit(&board, PLAN, 1);
    let first = task(&board, "hold");
    until(&board, &first, is("running"));
    let made = |title: &str| {
        let body = format!(r#"{{"title":"{title}"}}"#);
        text(&call(&board, "POST /api/cards", &body), "id").to_string()
    };
    let (spoken, dragged) = (made("Spoken"), made("Dragged"));
    on(&board, &spoken, "message", r#"{"text":"hold the red one"}"#);
    on(&board, &dragged, "move", r#"{"column":"planning"}"#);
    until(&board, &spoken, at(1));
    until(&board, &dragged, at(2));
    on(&board, &spoken, "message", r#"{"text":"and the blue one"}"#);
    until(&board, &spoken, at(1));
    let (status, _) = asked(
        &board,
        &who("ana", Role::Admin),
        (&format!("POST /api/cards/{spoken}/start"), "{}"),
    );
    assert_eq!(status, 409);
    logged(&folder, "hold");
    assert_eq!(turns(&folder), 1);
    on(&board, &first, "stop", "{}");
    until(&board, &spoken, is("running"));
    logged(&folder, "hold the red one");
    logged(&folder, "and the blue one");
    until(&board, &first, is("failed"));
    on(&board, &first, "start", "{}");
    until(&board, &first, at(2));
}

#[test]
fn a_task_stopped_or_moved_leaves_the_queue_and_retry_says_its_words_again() {
    let folder = Scratch::new("lanes-leaves");
    let board = opened(&folder);
    limit(&board, BUILD, 1);
    let all = ["One", "Two", "Three"].map(|title| planned(&board, title));
    for id in &all {
        accept(&board, id);
    }
    until(&board, &all[2], at(2));
    let stopped = on(&board, &all[1], "stop", "{}");
    assert_eq!(stopped.to_json(), r#"{"stopped":true}"#);
    let second = until(&board, &all[1], is("failed"));
    assert_eq!(second.get("lane"), Some(&Value::Null));
    until(&board, &all[2], at(1));
    on(&board, &all[2], "move", r#"{"column":"review"}"#);
    let third = until(&board, &all[2], |card| {
        card.get("lane") == Some(&Value::Null)
    });
    assert_eq!(text(&third, "state"), "idle");
    on(&board, &all[1], "start", "{}");
    until(&board, &all[1], at(1));
    on(&board, &all[0], "stop", "{}");
    until(&board, &all[1], is("running"));
    logged(&folder, "The plan is approved");
    let log = folder.read("log");
    let approved = log
        .lines()
        .filter(|line| line.contains("The plan is approved"));
    assert_eq!(approved.count(), 1);
}

#[test]
fn a_message_queued_on_a_working_task_goes_on_in_its_own_place() {
    let folder = Scratch::new("lanes-own");
    folder.write("log.fine", "");
    let board = opened(&folder);
    limit(&board, PLAN, 1);
    let first = task(&board, "hold");
    until(&board, &first, is("running"));
    let second = task(&board, "hold too");
    until(&board, &second, at(1));
    on(&board, &first, "message", r#"{"text":"look here instead"}"#);
    let queued = card(&board, &first);
    let item = text(&list(&queued, "queued")[0], "id").to_string();
    on(&board, &first, "queued", &format!(r#"{{"item":"{item}"}}"#));
    logged(&folder, "look here instead");
    assert!(at(1)(&card(&board, &second)));
}

fn pause(board: &Board, lane: &str, on: bool) -> Value {
    let body = format!(r#"{{"lane":"{lane}","paused":{on}}}"#);
    call(board, "PUT /api/server/queue", &body)
}

fn stopped(told: &Value) -> [bool; 3] {
    let lanes = told.get("lanes").unwrap();
    LANES.map(|lane| lanes.get(lane).unwrap().get("paused") == Some(&Value::Bool(true)))
}

fn paused_by(told: &Value) -> String {
    let lanes = told.get("lanes").unwrap_or(&Value::Null);
    text(lanes, "paused").to_string()
}

#[test]
fn a_paused_queue_starts_nothing_until_resumed_and_what_runs_goes_on() {
    let folder = Scratch::new("lanes-pause");
    let waiting = {
        let board = opened(&folder);
        let runs = task(&board, "hold");
        until(&board, &runs, is("running"));
        assert_eq!(stopped(&pause(&board, PLAN, true)), [true, false, false]);
        let waiting = task(&board, "hold later");
        let held = until(&board, &waiting, at(1));
        assert!(held.to_json().contains(r#""paused":true"#));
        assert_eq!(text(&card(&board, &runs), "state"), "running");
        board.flow.lanes.pause(true);
        assert_eq!(paused_by(&call(&board, "GET /api/server", "")), "update");
        board.flow.lanes.pause(false);
        board.flow.admits();
        until(&board, &waiting, at(1));
        board.stop();
        waiting
    };
    let board = opened(&folder);
    assert_eq!(
        stopped(&call(&board, "GET /api/state", "")),
        [true, false, false]
    );
    until(&board, &waiting, at(1));
    assert_eq!(stopped(&pause(&board, PLAN, false)), [false, false, false]);
    until(&board, &waiting, is("running"));
    let acts = folder.read("acts");
    assert!(acts.contains(r#"ana lanes pause [("lane", "planning")]"#));
    assert!(acts.contains(r#"ana lanes resume [("lane", "planning")]"#));
}

#[test]
fn a_stage_paused_by_hand_leaves_the_other_one_going() {
    let folder = Scratch::new("lanes-apart");
    let board = opened(&folder);
    let builds = ["One", "Two"].map(|title| planned(&board, title));
    pause(&board, PLAN, true);
    let plans = task(&board, "hold");
    until(&board, &plans, at(1));
    accept(&board, &builds[0]);
    until(&board, &builds[0], is("running"));
    pause(&board, PLAN, false);
    pause(&board, BUILD, true);
    until(&board, &plans, is("running"));
    accept(&board, &builds[1]);
    let held = until(&board, &builds[1], at(1));
    assert_eq!(text(held.get("lane").unwrap(), "name"), BUILD);
    let ana = who("ana", Role::Admin);
    let nameless = ("PUT /api/server/queue", r#"{"paused":true}"#);
    assert_eq!(asked(&board, &ana, nameless).0, 400);
}

#[test]
fn a_queue_paused_before_each_stage_had_its_own_pause_stays_paused_whole() {
    let folder = Scratch::new("lanes-former");
    folder.write(
        "lanes.json",
        r#"{"planning":null,"working":4,"paused":true}"#,
    );
    let kept = Limits::load(&folder.0);
    assert!(LANES.into_iter().all(|lane| kept.paused(lane)));
}

#[test]
fn a_task_moved_to_the_front_starts_first_and_only_a_queued_one_moves() {
    let folder = Scratch::new("lanes-front");
    let board = opened(&folder);
    limit(&board, PLAN, 1);
    let first = task(&board, "hold");
    until(&board, &first, is("running"));
    let all = ["hold a", "hold b", "hold c"].map(|title| task(&board, title));
    until(&board, &all[2], at(3));
    on(&board, &all[2], "front", "{}");
    until(&board, &all[2], at(1));
    until(&board, &all[0], at(2));
    until(&board, &all[1], at(3));
    on(&board, &all[2], "front", "{}");
    until(&board, &all[2], at(1));
    let line = format!("POST /api/cards/{first}/front");
    let ana = who("ana", Role::Admin);
    assert_eq!(asked(&board, &ana, (&line, "{}")).0, 409);
    let eva = who("eva", Role::Approver);
    let line = format!("POST /api/cards/{}/front", all[1]);
    assert_eq!(asked(&board, &eva, (&line, "{}")).0, 403);
    on(&board, &first, "stop", "{}");
    until(&board, &all[2], is("running"));
    until(&board, &all[0], at(1));
}

#[test]
fn only_an_administrator_reads_or_changes_the_limits_and_the_change_is_noted() {
    let folder = Scratch::new("lanes-roles");
    let board = opened(&folder);
    let change = r#"{"lane":"working","limit":2}"#;
    for role in [Role::Viewer, Role::Approver, Role::Operator] {
        let bia = who("bia", role);
        assert_eq!(asked(&board, &bia, ("PUT /api/server", change)).0, 403);
        assert_eq!(asked(&board, &bia, ("GET /api/server", "")).0, 403);
        let stops = ("PUT /api/server/queue", r#"{"paused":true}"#);
        assert_eq!(asked(&board, &bia, stops).0, 403);
    }
    let ana = who("ana", Role::Admin);
    for bad in [
        r#"{"lane":"done","limit":2}"#,
        r#"{"lane":"working","limit":65}"#,
        r#"{"lane":"working","limit":-1}"#,
        r#"{"lane":"working"}"#,
    ] {
        assert_eq!(
            asked(&board, &ana, ("PUT /api/server", bad)).0,
            400,
            "{bad}"
        );
    }
    assert_eq!(asked(&board, &ana, ("PUT /api/server/queue", "{}")).0, 400);
    limit(&board, BUILD, 2);
    let told = call(&board, "GET /api/server", "").to_json();
    assert!(
        told.contains(r#""planning":{"limit":null,"busy":0,"paused":false}"#),
        "{told}"
    );
    assert!(
        told.contains(r#""working":{"limit":2,"busy":0,"paused":false}"#),
        "{told}"
    );
    let acts = folder.read("acts");
    assert!(acts.contains(r#"ana limit change [("lane", "working"), ("limit", "2")"#));
    assert!(acts.contains("bia limit change refused"));
    let kept = Limits::load(&folder.0.join("home/board"));
    assert_eq!((kept.of(PLAN), kept.of(BUILD)), (None, Some(2)));
}

#[test]
fn a_file_of_limits_that_cannot_be_read_leaves_the_usual_ones() {
    let folder = Scratch::new("lanes-file");
    for text in ["", "{", r#"{"working":40}"#, r#"{"working":90,"server":9}"#] {
        folder.write("lanes.json", text);
        let kept = Limits::load(&folder.0);
        assert_eq!(LANES.map(|lane| kept.of(lane)), [None; 3], "{text}");
        assert_eq!(kept.central(), Some(4), "{text}");
    }
}

#[test]
fn the_build_limit_of_an_older_version_is_the_one_of_the_central_server() {
    let folder = Scratch::new("lanes-older");
    folder.write("lanes.json", r#"{"planning":3,"working":2}"#);
    let kept = Limits::load(&folder.0);
    assert_eq!((kept.of(PLAN), kept.of(BUILD)), (Some(3), None));
    assert_eq!(kept.central(), Some(2));
    kept.save(&folder.0).unwrap();
    assert_eq!(Limits::load(&folder.0), kept);
    folder.write("lanes.json", r#"{"working":null}"#);
    assert_eq!(Limits::load(&folder.0).central(), None);
}

#[test]
fn a_worker_s_limit_counts_plans_builds_and_reviews_together() {
    let folder = Scratch::new("lanes-together");
    let board = opened(&folder);
    let body = r#"{"worker":"server","limit":1}"#;
    call(&board, "PUT /api/server/workers", body);
    let build = planned(&board, "One");
    let plan = task(&board, "hold");
    until(&board, &plan, is("running"));
    accept(&board, &build);
    until(&board, &build, at(1));
    on(&board, &plan, "stop", "{}");
    until(&board, &build, is("running"));
}

#[test]
fn only_a_working_agent_or_one_on_its_way_holds_a_place() {
    let made = |fields: &str| Card(parsed(fields));
    let holds = |fields: &str| placed(&made(fields));
    assert_eq!(
        holds(r#"{"state":"running","column":"review"}"#),
        Some(BUILD)
    );
    assert_eq!(
        holds(r#"{"state":"running","column":"planning"}"#),
        Some(PLAN)
    );
    assert_eq!(holds(r#"{"state":"waiting","column":"working"}"#), None);
    assert_eq!(
        holds(r#"{"state":"idle","column":"working","starting":{"text":"a","lane":"planning"}}"#),
        Some(PLAN)
    );
    let turn = r#"{"state":"idle","column":"working","due":{"kind":"turn"}}"#;
    assert_eq!(holds(turn), Some(BUILD));
    let read = made(r#"{"state":"idle","column":"review","opinion":{"state":"running"}}"#);
    assert_eq!((placed(&read), seated(&read)), (None, Some(REVIEW)));
    let mut waits =
        made(r#"{"state":"idle","column":"working","lane":{"kind":"say","text":"go"}}"#);
    assert!(queued(&waits) && placed(&waits).is_none());
    assert!(left(&mut waits) && !queued(&waits));
    assert!(waits.0.to_json().contains(r#""unheard":{"text":"go""#));
}
