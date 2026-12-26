use crate::card::Card;
use crate::people::Person;
use crate::testing::{Folk, Scratch, environment, parsed};
use crate::value::{object, string, text};
use crate::{Asked, Board, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

const GH: &str = r##"#!/bin/sh
echo "gh $*" >> "$LOG"
case "$2" in
  view) [ -f "$LOG.blind" ] && { rm "$LOG.blind"; exit 1; }
    echo '{"url":"https://g/7","number":7,"state":"'$(cat "$LOG.state" 2>/dev/null || echo OPEN)'","additions":0,"deletions":0,"changedFiles":'$(cat "$LOG.files")',"mergeable":"'$(cat "$LOG.mergeable" 2>/dev/null)'","statusCheckRollup":['$(cat "$LOG.checks" 2>/dev/null)']}' ;;
  close)
    [ -f "$LOG.refuse" ] && { echo "not allowed to close" >&2; exit 1; }
    echo CLOSED > "$LOG.state"
    if [ -f "$LOG.then" ]; then . "$LOG.then"; fi ;;
  reopen) echo OPEN > "$LOG.state" ;;
esac
"##;

const ID: &str = "0000000c-0000-4000-8000-000000000000";

struct Ids;

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "a".repeat(length)
    }

    fn uuid(&self) -> String {
        "0000000d-0000-4000-8000-000000000000".to_string()
    }
}

fn noted(folder: &Scratch) -> crate::Noted {
    let path = folder.0.join("acts");
    Arc::new(move |person, did, fields| {
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&path)
            .unwrap();
        let fields: Vec<String> = fields.iter().map(|(n, v)| format!(" {n}={v}")).collect();
        writeln!(file, "{} {did}{}", person.id, fields.concat()).unwrap();
    })
}

fn opened(folder: &Scratch) -> Arc<Board> {
    folder.write("bin/gh", GH);
    folder.write("bin/agent", "#!/bin/sh\nexit 0\n");
    for name in ["bin/gh", "bin/agent"] {
        fs::set_permissions(folder.0.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut environment = environment();
    let path = format!("{}/bin:{}", folder.text(), environment[0].1);
    environment.push(("PATH".to_string(), path));
    let log = folder.0.join("log").to_string_lossy().into_owned();
    environment.push(("LOG".to_string(), log));
    Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("bin/agent"),
        workspace: folder.0.clone(),
        environment,
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Ids),
        noted: noted(folder),
        people: Arc::new(Folk::with(&[("ana", Role::Admin)])),
    })
    .unwrap()
}

fn reviewed(folder: &Scratch, board: &Board) {
    let tree = folder.0.join("tree");
    fs::create_dir_all(&tree).unwrap();
    let pull = object(vec![
        ("url", string("https://g/7")),
        ("number", Value::Number(7.0)),
        ("state", string("OPEN")),
        ("checks", string("passing")),
    ]);
    let fields = vec![
        ("title", string("Ship it")),
        ("column", string("review")),
        ("worktree", string(tree.to_string_lossy())),
        ("repo", string(tree.to_string_lossy())),
        ("pull", pull),
    ];
    board.flow.store.add(Card::blank(ID, fields), true);
}

fn person(role: Role) -> Person {
    Person {
        id: "ana".to_string(),
        name: "ana".to_string(),
        role,
        alone: false,
    }
}

fn closed(board: &Board, role: Role) -> (u16, Value) {
    let path = format!("/api/cards/{ID}/close");
    let asked = Asked {
        method: "POST",
        path: &path,
        query: "",
        body: b"{}",
    };
    let reply = board.answer(&asked, &person(role));
    (
        reply.status,
        parsed(&String::from_utf8(reply.body).unwrap()),
    )
}

fn held(board: &Board) -> (String, String) {
    let card = board.flow.store.get(ID).unwrap();
    let state = text(card.0.get("pull").unwrap(), "state").to_string();
    (card.text("column").to_string(), state)
}

fn told(column: &str, state: &str) -> (String, String) {
    (column.to_string(), state.to_string())
}

#[test]
fn an_operator_closes_a_pull_request_with_no_changes_and_the_task_moves_to_done() {
    let folder = Scratch::new("close");
    let board = opened(&folder);
    reviewed(&folder, &board);
    folder.write("log.files", "0");
    folder.write("log.checks", r#"{"status":"IN_PROGRESS"}"#);
    let (status, card) = closed(&board, Role::Operator);
    assert_eq!(status, 200, "{}", card.to_json());
    assert!(folder.read("log").contains("gh pr close 7"));
    assert_eq!(held(&board), told("done", "CLOSED"));
    let acts = folder.read("acts");
    let act = format!("ana task close task={ID}");
    assert!(acts.contains(&act), "{acts}");
    board.stop();
}

#[test]
fn a_pull_request_that_changes_a_file_or_does_not_say_is_never_closed() {
    let folder = Scratch::new("unclosed");
    let board = opened(&folder);
    reviewed(&folder, &board);
    for files in ["1", "null"] {
        folder.write("log.files", files);
        let (status, refused) = closed(&board, Role::Operator);
        assert_eq!(status, 409);
        let why = "pull request #7 has changes; review them first";
        assert_eq!(text(&refused, "error"), why);
    }
    folder.write("log.files", "0");
    for role in [Role::Viewer, Role::Approver] {
        assert_eq!(closed(&board, role).0, 403);
    }
    assert!(!folder.read("log").contains("gh pr close"));
    assert_eq!(held(&board).0, "review");
    board.stop();
}

#[test]
fn a_close_github_refuses_leaves_the_task_in_review_and_says_why() {
    let folder = Scratch::new("refused-close");
    let board = opened(&folder);
    reviewed(&folder, &board);
    folder.write("log.files", "0");
    folder.write("log.refuse", "");
    let (status, refused) = closed(&board, Role::Operator);
    assert_eq!(status, 409);
    let why = "gh pr close #7 failed: not allowed to close; check gh auth status";
    assert_eq!(text(&refused, "error"), why);
    assert_eq!(held(&board), told("review", "OPEN"));
    fs::remove_file(folder.0.join("log.refuse")).unwrap();
    assert_eq!(closed(&board, Role::Operator).0, 200);
    board
        .flow
        .store
        .change(ID, |card| card.set("pull", Value::Null));
    let (status, refused) = closed(&board, Role::Operator);
    assert_eq!(status, 409);
    let why = "this task has no open pull request to close";
    assert_eq!(text(&refused, "error"), why);
    board.stop();
}

#[test]
fn a_push_that_lands_while_it_closes_has_the_pull_request_opened_again() {
    let folder = Scratch::new("raced-close");
    let board = opened(&folder);
    reviewed(&folder, &board);
    folder.write("log.files", "0");
    folder.write("log.then", r#"echo 2 > "$LOG.files""#);
    assert_eq!(closed(&board, Role::Operator).0, 409);
    assert!(folder.read("log").contains("gh pr reopen 7"));
    assert_eq!(held(&board), told("review", "OPEN"));
    board.stop();
}

#[test]
fn a_task_with_a_repository_still_to_deliver_is_not_finished() {
    let folder = Scratch::new("half-close");
    let board = opened(&folder);
    reviewed(&folder, &board);
    folder.write("log.files", "0");
    board.flow.store.change(ID, |card| {
        crate::reviewing::opens(card);
        crate::reviewing::fails(card, "no access");
    });
    let (status, refused) = closed(&board, Role::Operator);
    assert_eq!(status, 409);
    assert_eq!(text(&refused, "error"), crate::concluding::MISSING);
    assert_eq!(held(&board), told("review", "OPEN"));
    board.stop();
}

#[test]
fn a_pull_request_the_board_knew_as_closed_is_looked_at_again() {
    let folder = Scratch::new("reopened-close");
    let board = opened(&folder);
    reviewed(&folder, &board);
    folder.write("log.files", "4");
    board.flow.store.change(ID, |card| {
        let pull = crate::value::within(&mut card.0, "pull").unwrap();
        crate::value::set(pull, "state", string("CLOSED"));
    });
    assert_eq!(closed(&board, Role::Operator).0, 409);
    assert_eq!(held(&board).0, "review");
    board.stop();
}

#[test]
fn a_close_the_server_stopped_in_the_middle_of_is_finished_when_it_opens_again() {
    let folder = Scratch::new("cut-close");
    let board = opened(&folder);
    reviewed(&folder, &board);
    folder.write("log.files", "0");
    folder.write("log.state", "CLOSED");
    let which = board.flow.store.change(ID, crate::due::closing);
    let which = which.flatten().unwrap();
    board.flow.closes_again(ID, &which);
    assert_eq!(held(&board), told("done", "CLOSED"));
    let card = board.flow.store.get(ID).unwrap();
    assert!(crate::due::due(&card).is_none());
    board.stop();
}

#[test]
fn a_close_that_worked_finishes_the_task_although_github_cannot_be_read_after_it() {
    let folder = Scratch::new("blind-close");
    let board = opened(&folder);
    reviewed(&folder, &board);
    folder.write("log.files", "0");
    folder.write("log.then", r#": > "$LOG.blind""#);
    let (status, card) = closed(&board, Role::Operator);
    assert_eq!(status, 200, "{}", card.to_json());
    assert!(!folder.0.join("log.blind").exists());
    assert_eq!(held(&board), told("done", "CLOSED"));
    board.stop();
}
