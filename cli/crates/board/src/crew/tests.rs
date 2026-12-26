use super::placing::{chosen, picked};
use super::{AUTO, CENTRAL, Crew, Place, Seen, Workers};
use crate::Board;
use crate::lanes::tests::{asked, call, card, is, opened, task, until, who};
use crate::testing::{Scratch, card as blank};
use crate::value::{list, text};
use access::Role;
use json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Fleet {
    online: Mutex<Vec<Seen>>,
    dismissed: Mutex<Vec<String>>,
    forgotten: Mutex<Vec<String>>,
}

impl Workers for Fleet {
    fn online(&self) -> Vec<Seen> {
        self.online.lock().unwrap().clone()
    }

    fn dismiss(&self, id: &str) {
        self.dismissed.lock().unwrap().push(id.to_string());
        self.online.lock().unwrap().retain(|seen| seen.id != id);
    }

    fn forget(&self, task: &str) {
        self.forgotten.lock().unwrap().push(task.to_string());
    }
}

fn seen(id: &str, cores: u64) -> Seen {
    Seen {
        id: id.to_string(),
        name: format!("Mac {id}"),
        cores,
        memory: 8,
        processor: 10,
        used: 1,
        lacks: String::new(),
    }
}

fn place(id: &str, limit: usize, online: bool) -> Place {
    Place {
        id: id.to_string(),
        name: id.to_string(),
        limit: Some(limit),
        online,
        lacks: String::new(),
    }
}

fn led(folder: &Scratch, workers: &[Seen]) -> (Arc<Board>, Arc<Fleet>) {
    folder.write("home/config.json", r#"{"sandbox":"docker"}"#);
    let board = opened(folder);
    let fleet = Arc::new(Fleet::default());
    *fleet.online.lock().unwrap() = workers.to_vec();
    board.worked_by(fleet.clone());
    (board, fleet)
}

fn notes(card: &Value) -> Vec<String> {
    let items = list(card, "items").iter();
    let notes = items.filter(|item| text(item, "about") == "worker");
    notes.map(|item| text(item, "text").to_string()).collect()
}

fn placed(folder: &Scratch, id: &str) -> String {
    folder.read(&format!("home/board/placed/{id}"))
}

fn on(card: &Value) -> String {
    let place = card.get("place").map(|place| text(place, "id").to_string());
    place.unwrap_or_default()
}

#[test]
fn the_freest_place_takes_the_task_and_a_worker_goes_before_the_central_server() {
    let places = [
        place(CENTRAL, 4, true),
        place("a", 4, true),
        place("b", 4, true),
    ];
    let free = HashMap::new();
    let card = blank("{}");
    let id = |busy: &HashMap<String, usize>| picked(&card, &places, (busy, true)).unwrap().id;
    assert_eq!(id(&free), CENTRAL);
    let busy = HashMap::from([(CENTRAL.to_string(), 1), ("a".to_string(), 1)]);
    assert_eq!(id(&busy), "b");
    let away = blank(r#"{"place":{"id":"a"}}"#);
    assert_eq!(picked(&away, &places, (&free, true)).unwrap().id, "a");
}

#[test]
fn a_chosen_worker_is_waited_for_while_it_is_full_and_left_while_it_is_away() {
    let card = blank(r#"{"worker":"a"}"#);
    let busy = HashMap::from([("a".to_string(), 1)]);
    let full = [place(CENTRAL, 4, true), place("a", 1, true)];
    assert!(picked(&card, &full, (&busy, true)).is_none());
    let away = [place(CENTRAL, 4, true), place("a", 1, false)];
    assert_eq!(picked(&card, &away, (&busy, true)).unwrap().id, CENTRAL);
    assert_eq!(chosen(&blank(&format!(r#"{{"worker":"{AUTO}"}}"#))), None);
}

#[test]
fn a_task_goes_to_the_chosen_worker_says_so_once_and_the_agent_finds_where() {
    let folder = Scratch::new("crew-chosen");
    let (board, fleet) = led(&folder, &[seen("a", 12)]);
    let body = r#"{"title":"One","start":true,"worker":"a"}"#;
    let id = text(&call(&board, "POST /api/cards", body), "id").to_string();
    let found = until(&board, &id, is("waiting"));
    assert_eq!(on(&found), "a");
    assert_eq!(notes(&found), ["Running on Mac a"]);
    assert_eq!(placed(&folder, &id), "a\nMac a\n");
    call(
        &board,
        &format!("DELETE /api/cards/{id}"),
        r#"{"stop":true}"#,
    );
    assert_eq!(placed(&folder, &id), "");
    assert_eq!(*fleet.forgotten.lock().unwrap(), [id]);
}

#[test]
fn with_no_worker_a_task_stays_on_the_server_and_says_nothing() {
    let folder = Scratch::new("crew-none");
    let board = opened(&folder);
    let id = task(&board, "One");
    let found = until(&board, &id, is("waiting"));
    assert!(on(&found).is_empty() && notes(&found).is_empty());
    assert!(placed(&folder, &id).is_empty());
}

fn working(board: &Board, worker: &str) -> String {
    let body = format!(r#"{{"title":"hold","start":true,"worker":"{worker}"}}"#);
    let id = text(&call(board, "POST /api/cards", &body), "id").to_string();
    until(board, &id, is("running"));
    id
}

#[test]
fn a_worker_without_the_image_of_the_commands_loses_its_task_at_once_and_takes_no_other() {
    let folder = Scratch::new("crew-lacks");
    let (board, fleet) = led(&folder, &[seen("a", 12)]);
    let id = working(&board, "a");
    fleet.online.lock().unwrap()[0].lacks = "localhost/tools:1".to_string();
    board.flow.crews();
    let found = card(&board, &id);
    assert!(on(&found).is_empty(), "{}", found.to_json());
    assert!(placed(&folder, &id).is_empty());
    assert_eq!(
        notes(&found)[1..],
        [
            "Mac a does not have the image the commands run in",
            "Running on the central server"
        ]
    );
    let other = working(&board, "a");
    assert!(on(&card(&board, &other)).is_empty());
}

#[test]
fn a_lost_worker_is_waited_for_and_then_the_task_goes_on_on_another() {
    let folder = Scratch::new("crew-lost");
    let (board, fleet) = led(&folder, &[seen("a", 12), seen("b", 12)]);
    let id = working(&board, "a");
    fleet.online.lock().unwrap().retain(|seen| seen.id != "a");
    board.flow.crews();
    let lost = card(&board, &id);
    assert!(lost.get("away").is_some_and(|away| *away != Value::Null));
    assert_eq!(placed(&folder, &id), "a\nMac a\naway\n");
    fleet.online.lock().unwrap().push(seen("a", 12));
    board.flow.crews();
    assert_eq!(placed(&folder, &id), "a\nMac a\n");
    fleet.online.lock().unwrap().retain(|seen| seen.id != "a");
    board.flow.crews();
    let old = crate::testing::parsed(r#"{"at":1}"#);
    board.flow.store.change(&id, |card| card.set("away", old));
    board.flow.crews();
    let moved = card(&board, &id);
    assert_ne!(on(&moved), "a");
    assert_eq!(moved.get("away"), Some(&Value::Null));
    let said = notes(&moved);
    assert!(
        said.last().unwrap().starts_with("Mac a did not come back"),
        "{said:?}"
    );
}

#[test]
fn a_person_moves_a_waiting_task_at_once_and_a_disconnected_worker_leaves_its_tasks() {
    let folder = Scratch::new("crew-moves");
    let (board, fleet) = led(&folder, &[seen("a", 12), seen("b", 12)]);
    let id = working(&board, "a");
    call(
        &board,
        &format!("PATCH /api/cards/{id}"),
        r#"{"worker":"b"}"#,
    );
    assert_eq!(on(&card(&board, &id)), "b");
    let told = call(&board, "DELETE /api/server/workers", r#"{"worker":"b"}"#);
    assert_eq!(list(&told, "workers").len(), 2);
    assert_eq!(*fleet.dismissed.lock().unwrap(), ["b"]);
    board.flow.crews();
    board.flow.crews();
    assert_ne!(on(&card(&board, &id)), "b");
    let admin = who("ana", Role::Admin);
    let line = format!("PATCH /api/cards/{id}");
    let (status, _) = asked(&board, &admin, (&line, r#"{"worker":"gone"}"#));
    assert_eq!(status, 409);
}

#[test]
fn only_an_administrator_changes_the_limit_which_a_restart_keeps() {
    let folder = Scratch::new("crew-limit");
    let (board, _fleet) = led(&folder, &[seen("a", 12)]);
    let body = r#"{"worker":"a","limit":7}"#;
    let operator = who("bia", Role::Operator);
    let (status, _) = asked(&board, &operator, ("PUT /api/server/workers", body));
    assert_eq!(status, 403);
    call(&board, "PUT /api/server/workers", body);
    call(
        &board,
        "PUT /api/server/workers",
        r#"{"worker":"server","limit":2}"#,
    );
    let kept = Crew::open(&folder.0.join("home/board"));
    let limits = kept.places(board.flow.lanes.central());
    let limits: Vec<_> = limits.iter().map(|place| place.limit).collect();
    assert_eq!(limits, [Some(2), Some(7)]);
    call(
        &board,
        "PUT /api/server/workers",
        r#"{"worker":"server","limit":3}"#,
    );
    let told = call(&board, "GET /api/server/workers", "");
    assert!(
        told.to_json()
            .starts_with(r#"{"workers":[{"id":"server","limit":3"#)
    );
    let state = call(&board, "GET /api/state", "");
    assert!(
        told.get("lanes")
            .is_some_and(|lanes| Some(lanes) == state.get("lanes"))
    );
}
