use super::automatic::{HOLD, PATIENCE, newer, night};
use super::{LAPSE, Latest, MINUTE, Updates};
use crate::Board;
use crate::lanes::tests::{asked, at, call, card, is, limit, opened, task, until, who};
use crate::machine::now;
use crate::testing::Scratch;
use crate::value::text;
use access::Role;
use json::Value;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const VERSION: &str = "/api/server/version";

struct Fake {
    newest: Mutex<Result<String, String>>,
    ready: AtomicBool,
    broken: AtomicBool,
    asked: AtomicUsize,
}

impl Updates for Fake {
    fn current(&self) -> String {
        "0.9.0".to_string()
    }

    fn newest(&self) -> Result<Latest, String> {
        let newest = self.newest.lock().unwrap().clone();
        newest.map(|tag| Latest {
            tag,
            news: vec!["Pause the queue".to_string()],
        })
    }

    fn ready(&self) -> bool {
        self.ready.load(Ordering::SeqCst)
    }

    fn ask(&self) -> Result<(), String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        match self.broken.load(Ordering::SeqCst) {
            true => Err("no".to_string()),
            false => Ok(()),
        }
    }
}

fn updating(folder: &Scratch) -> (Arc<Board>, Arc<Fake>) {
    let board = opened(folder);
    let fake = Arc::new(Fake {
        newest: Mutex::new(Ok("v0.10.0".to_string())),
        ready: AtomicBool::new(true),
        broken: AtomicBool::new(false),
        asked: AtomicUsize::new(0),
    });
    board.updated_by(fake.clone());
    (board, fake)
}

fn version(board: &Board) -> Value {
    call(board, &format!("GET {VERSION}"), "")
}

fn shown(board: &Board) -> String {
    let state = call(board, "GET /api/state", "");
    state.get("updating").unwrap().to_json()
}

fn tries(board: &Board, line: &str) -> u16 {
    asked(board, &who("ana", Role::Admin), (line, "{}")).0
}

fn wait(ready: impl Fn() -> bool, what: &str) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_version_is_newer_by_its_numbers_and_never_by_its_letters() {
    assert!(newer("v0.10.0", "0.9.9") && newer("1.0.0", "0.99.0"));
    assert!(!newer("0.9.0", "0.9.0") && !newer("0.8.9", "0.9.0"));
    assert!(!newer("", "0.9.0") && !newer("v1.0", "0.9.0") && !newer("1.0.0-x", "0.9.0"));
}

#[test]
fn the_night_is_the_one_of_whoever_chose_it() {
    let at = |hour: u64| hour * 60 * MINUTE;
    assert!(night(at(3), 0) && night(at(4), 0));
    assert!(!night(at(2), 0) && !night(at(5), 0));
    assert!(night(at(6), 180) && !night(at(3), 180));
    assert!(night(at(27 - 9), -540));
}

#[test]
fn an_update_pauses_the_queue_and_refuses_changes_until_it_ends() {
    let folder = Scratch::new("updating-pause");
    let (board, fake) = updating(&folder);
    limit(&board, "planning", 1);
    let runs = task(&board, "hold");
    until(&board, &runs, is("running"));
    let late = task(&board, "hold too");
    until(&board, &late, at(1));
    assert_eq!(text(&version(&board), "next"), "0.10.0");
    assert_eq!(tries(&board, "POST /api/server/update"), 200);
    assert_eq!(fake.asked.load(Ordering::SeqCst), 1);
    let one = r#"{"phase":"waiting","waiting":1}"#;
    wait(|| shown(&board) == one, "only what runs is waited for");
    for line in ["POST /api/cards", "PUT /api/server", "DELETE /api/console"] {
        assert_eq!(tries(&board, line), 423, "{line}");
    }
    assert_eq!(tries(&board, "POST /api/server/update"), 423);
    assert_eq!(board.updates("waiting", 2), "3");
    board.flow.stopped(&runs);
    board.flow.admits();
    assert!(at(1)(&card(&board, &late)));
    wait(|| board.updates("waiting", 0) == "0", "nothing runs");
    assert_eq!(board.updates("installing", 0), "ok");
    assert_eq!(shown(&board), r#"{"phase":"installing"}"#);
    assert_eq!(tries(&board, "DELETE /api/server/update"), 409);
    assert_eq!(board.updates("failed", 0), "ok");
    assert_eq!(shown(&board), "null");
    until(&board, &late, is("running"));
    assert!(text(&version(&board), "problem").contains("did not finish"));
}

#[test]
fn a_task_that_waits_for_a_person_does_not_hold_the_update() {
    let folder = Scratch::new("updating-asks");
    let (board, _) = updating(&folder);
    let asks = task(&board, "quiz");
    until(&board, &asks, is("waiting"));
    assert_eq!(board.working(), 1);
    assert_eq!(board.updates("waiting", 0), "0");
    assert!(folder.read("acts").contains("server update start"));
}

fn only_an_administrator(board: &Board) {
    let bia = who("bia", Role::Operator);
    for line in ["DELETE /api/server/update", "POST /api/server/update/now"] {
        assert_eq!(asked(board, &bia, (line, "{}")).0, 403, "{line}");
    }
    assert_eq!(asked(board, &bia, ("GET /api/server/updating", "")).0, 200);
}

#[test]
fn an_administrator_hurries_or_cancels_it_and_nobody_else_does() {
    let folder = Scratch::new("updating-wish");
    let (board, _) = updating(&folder);
    version(&board);
    assert_eq!(tries(&board, "DELETE /api/server/update"), 409);
    assert_eq!(tries(&board, "POST /api/server/update"), 200);
    only_an_administrator(&board);
    assert_eq!(tries(&board, "POST /api/server/update/now"), 200);
    assert_eq!(board.updates("waiting", 4), "now");
    assert_eq!(tries(&board, "DELETE /api/server/update"), 200);
    assert_eq!(shown(&board), "null");
    assert_ne!(tries(&board, "POST /api/inbox/read"), 423);
    assert_eq!(board.updates("installing", 0), "cancelled");
    assert_eq!(board.updates("failed", 0), "ok");
    assert_eq!(text(&version(&board), "problem"), "");
    let acts = folder.read("acts");
    for did in ["ana update start", "ana update hurry", "ana update cancel"] {
        assert!(acts.contains(did), "{acts}");
    }
}

#[test]
fn a_wait_nobody_carries_on_lets_go_by_itself() {
    let folder = Scratch::new("updating-lapse");
    let (board, _) = updating(&folder);
    board.updates("waiting", 0);
    board.updating.lapsed(now() + LAPSE - MINUTE);
    assert!(board.locked());
    board.updating.lapsed(now() + LAPSE + MINUTE);
    assert!(!board.locked());
    wait(|| !shown(&board).contains("phase"), "the page is told");
    drop(board);
    let (board, _) = updating(&folder);
    assert!(!board.locked());
}

#[test]
fn it_is_offered_only_where_it_can_be_asked_and_there_is_something_newer() {
    let folder = Scratch::new("updating-offer");
    let (board, fake) = updating(&folder);
    *fake.newest.lock().unwrap() = Ok("v0.9.0".to_string());
    assert_eq!(version(&board).get("next"), Some(&Value::Null));
    assert_eq!(tries(&board, "POST /api/server/update"), 409);
    *fake.newest.lock().unwrap() = Ok("v0.10.0".to_string());
    board.looks();
    fake.ready.store(false, Ordering::SeqCst);
    assert_eq!(tries(&board, "POST /api/server/update"), 409);
    assert_eq!(fake.asked.load(Ordering::SeqCst), 0);
    fake.ready.store(true, Ordering::SeqCst);
    fake.broken.store(true, Ordering::SeqCst);
    assert_eq!(tries(&board, "POST /api/server/update"), 500);
    assert!(!board.locked());
    *fake.newest.lock().unwrap() = Err("GitHub is away".to_string());
    board.looks();
    assert_eq!(text(&version(&board), "unread"), "GitHub is away");
}

#[test]
fn by_itself_it_asks_once_for_a_version_and_not_again_after_a_cancel() {
    let folder = Scratch::new("updating-alone");
    let (board, fake) = updating(&folder);
    let change = format!("PUT {VERSION}");
    let bad = asked(
        &board,
        &who("ana", Role::Admin),
        (&change, r#"{"when":"idle"}"#),
    );
    assert_eq!(bad.0, 400);
    let runs = task(&board, "hold");
    until(&board, &runs, is("running"));
    call(&board, &change, r#"{"on":true,"when":"idle","offset":180}"#);
    board.looks();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(fake.asked.load(Ordering::SeqCst), 0);
    board.flow.stopped(&runs);
    let asks = |count| fake.asked.load(Ordering::SeqCst) == count;
    wait(|| asks(1), "it asks once nothing runs");
    call(&board, "DELETE /api/server/update", "");
    assert_eq!(board.updates("waiting", 0), "cancelled");
    std::thread::sleep(Duration::from_millis(1500));
    assert!(asks(1));
    assert!(folder.read("home/board/update.json").contains("0.10.0"));
    assert!(folder.read("acts").contains("ana update change"));
}

fn by_itself(board: &Board) {
    let change = format!("PUT {VERSION}");
    call(board, &change, r#"{"on":true,"when":"idle"}"#);
    board.looks();
}

#[test]
fn work_that_never_stops_holds_the_queue_in_the_end_and_is_never_cut() {
    let folder = Scratch::new("updating-starved");
    let (board, fake) = updating(&folder);
    let runs = task(&board, "hold");
    until(&board, &runs, is("running"));
    by_itself(&board);
    let start = now();
    let holds = |at: u64| {
        assert!(!board.wants(at));
        board.updating.held().holding
    };
    assert!(!holds(start) && !holds(start + PATIENCE - MINUTE));
    assert!(holds(start + PATIENCE + MINUTE));
    assert!(!holds(start + PATIENCE + HOLD + MINUTE));
    assert!(holds(start + 2 * PATIENCE + HOLD + 2 * MINUTE));
    assert_eq!(fake.asked.load(Ordering::SeqCst), 0);
    assert!(is("running")(&card(&board, &runs)));
    assert!(!board.locked());
}

#[test]
fn while_the_queue_is_held_new_work_waits_and_the_update_starts_once_nothing_runs() {
    let folder = Scratch::new("updating-held");
    let (board, fake) = updating(&folder);
    let runs = task(&board, "hold");
    until(&board, &runs, is("running"));
    by_itself(&board);
    board.updating.held().due = now() - PATIENCE - MINUTE;
    wait(|| board.updating.held().holding, "the queue is held");
    wait(|| board.flow.lanes.pause(true), "the lanes are paused");
    let late = task(&board, "hold too");
    until(&board, &late, at(1));
    assert_eq!(fake.asked.load(Ordering::SeqCst), 0);
    board.flow.stopped(&runs);
    wait(|| fake.asked.load(Ordering::SeqCst) == 1, "it asks");
    assert!(at(1)(&card(&board, &late)));
    call(&board, "DELETE /api/server/update", "");
    until(&board, &late, is("running"));
}

#[test]
fn by_itself_it_does_not_wait_for_a_task_that_waits_for_a_person() {
    let folder = Scratch::new("updating-asked");
    let (board, fake) = updating(&folder);
    let asks = task(&board, "quiz");
    until(&board, &asks, is("waiting"));
    by_itself(&board);
    wait(|| fake.asked.load(Ordering::SeqCst) == 1, "it asks");
}
