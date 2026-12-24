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
use std::time::{Duration, Instant};

const GH: &str = r##"#!/bin/sh
echo "gh $*" >> "$LOG"
case "$2" in
  view) echo '{"url":"https://g/7","number":7,"state":"'$(cat "$LOG.state" 2>/dev/null || echo OPEN)'","additions":3,"deletions":1,"mergeable":"'$(cat "$LOG.mergeable" 2>/dev/null)'","statusCheckRollup":['$(cat "$LOG.checks" 2>/dev/null)']}' ;;
  merge)
    [ -f "$LOG.refuse" ] && { echo "not allowed to merge" >&2; exit 1; }
    left=$(cat "$LOG.failures" 2>/dev/null || echo 0)
    if [ "$left" -gt 0 ]; then
      echo $((left - 1)) > "$LOG.failures"
      [ -f "$LOG.then" ] && . "$LOG.then"
      echo "GraphQL: Something went wrong while executing your query. Please include \`D42A:3F4C\` when reporting this issue." >&2
      exit 1
    fi
    echo MERGED > "$LOG.state" ;;
esac
"##;

const MERGE: &str = r#"{"method":"merge"}"#;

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

fn merged(board: &Board, role: Role, body: &str) -> (u16, Value) {
    let path = format!("/api/cards/{ID}/merge");
    let asked = Asked {
        method: "POST",
        path: &path,
        query: "",
        body: body.as_bytes(),
    };
    let reply = board.answer(&asked, &person(role));
    (
        reply.status,
        parsed(&String::from_utf8(reply.body).unwrap()),
    )
}

fn column(board: &Board) -> String {
    let card = board.flow.store.get(ID).unwrap();
    card.text("column").to_string()
}

#[test]
fn an_operator_merges_the_pull_request_the_way_they_pick_and_the_task_moves_to_done() {
    let folder = Scratch::new("merge");
    let board = opened(&folder);
    reviewed(&folder, &board);
    let (status, card) = merged(&board, Role::Operator, r#"{"method":"squash"}"#);
    assert_eq!(status, 200, "{}", card.to_json());
    assert!(folder.read("log").contains("gh pr merge 7 --squash"));
    let start = Instant::now();
    while column(&board) != "done" {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
    let acts = folder.read("acts");
    assert!(
        acts.contains(&format!("ana task merge method=squash task={ID}")),
        "{acts}"
    );
    let (status, refused) = merged(&board, Role::Operator, r#"{"method":"merge"}"#);
    assert_eq!(status, 409);
    assert_eq!(text(&refused, "error"), "pull request #7 is already merged");
    board.stop();
}

#[test]
fn a_merge_is_refused_with_what_to_do_while_the_pull_request_cannot_be_merged() {
    let folder = Scratch::new("unmerged");
    let board = opened(&folder);
    reviewed(&folder, &board);
    let squash = r#"{"method":"squash"}"#;
    assert_eq!(
        merged(&board, Role::Operator, r#"{"method":"fast"}"#).0,
        400
    );
    for role in [Role::Viewer, Role::Approver] {
        assert_eq!(merged(&board, role, squash).0, 403);
    }
    for (checks, said) in [
        (
            r#"{"conclusion":"FAILURE"}"#,
            "are failing; fix them before merging",
        ),
        (
            r#"{"status":"IN_PROGRESS"}"#,
            "are still running; wait for them to pass",
        ),
    ] {
        folder.write("log.checks", checks);
        let (status, refused) = merged(&board, Role::Operator, squash);
        assert_eq!(status, 409);
        assert!(
            text(&refused, "error").ends_with(said),
            "{}",
            refused.to_json()
        );
    }
    folder.write("log.checks", "");
    folder.write("log.refuse", "");
    let (status, refused) = merged(&board, Role::Operator, squash);
    assert_eq!(status, 409);
    assert!(text(&refused, "error").contains("not allowed to merge"));
    folder.write("log.state", "CLOSED");
    let (_, refused) = merged(&board, Role::Operator, squash);
    assert_eq!(
        text(&refused, "error"),
        "pull request #7 is closed; reopen it on GitHub first"
    );
    assert_eq!(folder.read("log").matches("gh pr merge").count(), 1);
    assert_eq!(column(&board), "review");
    let acts = folder.read("acts");
    assert!(
        acts.contains("ana task merge refused method=squash"),
        "{acts}"
    );
    assert!(
        acts.contains("ana task merge failed method=squash"),
        "{acts}"
    );
    board.stop();
}

fn failing(name: &str, failures: &str, then: &str) -> (u16, Value, usize) {
    let folder = Scratch::new(name);
    let board = opened(&folder);
    reviewed(&folder, &board);
    folder.write("log.failures", failures);
    folder.write("log.then", then);
    let (status, told) = merged(&board, Role::Operator, MERGE);
    let tries = folder.read("log").matches("gh pr merge").count();
    board.stop();
    (status, told, tries)
}

#[test]
fn a_merge_github_fails_once_is_tried_again_and_goes_through() {
    let (status, told, tries) = failing("flaky", "1", "");
    assert_eq!((status, tries), (200, 2), "{}", told.to_json());
}

#[test]
fn a_merge_that_landed_although_github_answered_an_error_is_not_asked_again() {
    let landed = r#"echo MERGED > "$LOG.state""#;
    let (status, told, tries) = failing("landed", "9", landed);
    assert_eq!((status, tries), (200, 1), "{}", told.to_json());
}

#[test]
fn a_merge_github_keeps_failing_says_so_and_does_not_blame_the_sign_in() {
    let (status, told, tries) = failing("down", "9", "");
    assert_eq!((status, tries), (409, 3));
    assert_eq!(
        text(&told, "error"),
        "GitHub failed to merge pull request #7: GraphQL: Something went wrong while executing your query. Please include `D42A:3F4C` when reporting this issue; try again in a minute"
    );
}

#[test]
fn a_merge_stops_being_tried_once_the_pull_request_conflicts() {
    let clash = r#"echo CONFLICTING > "$LOG.mergeable""#;
    let (status, told, tries) = failing("clash", "9", clash);
    assert_eq!((status, tries), (409, 1));
    assert_eq!(
        text(&told, "error"),
        "pull request #7 conflicts with its base; resolve the conflict first"
    );
}

#[test]
fn a_task_without_a_pull_request_has_nothing_to_merge() {
    let folder = Scratch::new("nopull");
    let board = opened(&folder);
    board.flow.store.add(Card::blank(ID, Vec::new()), true);
    let (status, refused) = merged(&board, Role::Operator, r#"{"method":"merge"}"#);
    assert_eq!(status, 409);
    assert_eq!(
        text(&refused, "error"),
        "this task has no pull request; open one first"
    );
    board.stop();
}
