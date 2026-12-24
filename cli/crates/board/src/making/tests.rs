use super::shelf::{folder, names, rounds};
use super::{made, spoken};
use crate::board::{Asked, Reply};
use crate::card::Card;
use crate::lanes::tests::{at, crowded, emptied};
use crate::people::Person;
use crate::testing::{Folk, Scratch, environment, parsed, repository};
use crate::value::{list, text, whole};
use crate::{Board, Opening};
use access::Role;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const AGENT: &str = r##"#!/bin/sh
said() { printf '%s\n' "$1"; }
case "$1" in
  title | priority) cat > /dev/null; exit ;;
  kind)
    cat > "$DIR/asked"
    [ -f "$DIR/kind" ] || exit 1
    said '{"type":"result","text":"","session":"k-1","usage":{"cost":0.5},"duration_ms":0,"kind":"'$(cat "$DIR/kind")'"}'
    exit ;;
esac
echo "$*" >> "$DIR/log"
works() {
  [ -f "$DIR/call" ] || { said '{"type":"result","text":"Done.","session":"s-1","usage":{"cost":0.1},"duration_ms":5}'; said '{"type":"done","ok":true}'; return; }
  [ -f "$DIR/work" ] && . "$DIR/work"
  said '{"type":"tool_use","name":"TaskResult","input":'"$(cat "$DIR/call")"'}'
  said '{"type":"tool_result","name":"TaskResult","ok":true,"text":"Delivered"}'
  [ -f "$DIR/once" ] && rm "$DIR/call"
  said '{"type":"result","text":"Two versions.","session":"s-1","usage":{"cost":0.1},"duration_ms":5}'
  said '{"type":"done","ok":true}'
}
case "$2" in "") ;; *) works ;; esac
while IFS= read -r line; do
  echo "$line" >> "$DIR/log"
  case "$line" in *'"type":"message"'*) works ;; esac
done
"##;
const DRAW: &str = r##"mkdir -p results
for name in a b; do printf '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><text>%s %s</text></svg>' $name "$(date +%N)$$" > results/$name.svg; done
"##;
const TWO: &str = r##"{"kind":"image","caption":"Cold\n#cold","files":[{"path":"results/a.svg","name":"The glass"},{"path":"results/b.svg"}]}"##;

struct Ids;

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "a".repeat(length)
    }

    fn uuid(&self) -> String {
        static COUNT: AtomicU64 = AtomicU64::new(1);
        let count = COUNT.fetch_add(1, Ordering::SeqCst);
        format!("{count:08x}-0000-4000-8000-000000000000")
    }
}

struct Bench {
    folder: Scratch,
    board: Arc<Board>,
}

fn bench(name: &str) -> Bench {
    let folder = Scratch::new(name);
    folder.write("bin/agent", AGENT);
    let mode = fs::Permissions::from_mode(0o755);
    fs::set_permissions(folder.0.join("bin/agent"), mode).unwrap();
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
        people: Arc::new(Folk::with(&[("ana", Role::Admin), ("bia", Role::Viewer)])),
    });
    Bench {
        folder,
        board: board.unwrap(),
    }
}

fn person(id: &str, role: Role, alone: bool) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_string(),
        role,
        alone,
    }
}

fn reply(board: &Board, who: &Person, (line, body): (&str, &str)) -> Reply {
    let (method, address) = line.split_once(' ').unwrap();
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let body = crate::testing::modeled((method, path), body);
    let asked = Asked {
        method,
        path,
        query,
        body: body.as_bytes(),
    };
    board.answer(&asked, who)
}

fn ana() -> Person {
    person("ana", Role::Admin, false)
}

impl Bench {
    fn asks(&self, title: &str, project: &str) -> String {
        let body = format!(r#"{{"title":"{title}","project":"{project}","start":true}}"#);
        let made = reply(&self.board, &ana(), ("POST /api/cards", &body));
        let made = parsed(&String::from_utf8(made.body).unwrap());
        text(&made, "id").to_string()
    }

    fn says(&self, id: &str, words: &str) {
        let line = format!("POST /api/cards/{id}/message");
        let body = format!(r#"{{"text":"{words}"}}"#);
        assert_eq!(reply(&self.board, &ana(), (&line, &body)).status, 200);
        self.rests(id);
    }

    fn rests(&self, id: &str) -> Card {
        let start = Instant::now();
        loop {
            let card = self.board.flow.card(id).unwrap();
            let said = card
                .items()
                .iter()
                .any(|item| text(item, "kind") == "result");
            if said && self.board.working() == 0 {
                return card;
            }
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "{}",
                card.0.to_json()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn draws(&self) {
        self.folder.write("kind", "image");
        self.folder.write("work", DRAW);
        self.folder.write("call", TWO);
    }

    fn shop(&self) -> String {
        repository(&self.folder.0.join("repos/api"));
        let body = format!(
            r#"{{"name":"Shop","folders":["{}/repos"]}}"#,
            self.folder.text()
        );
        let made = reply(&self.board, &ana(), ("POST /api/projects", &body));
        let made = parsed(&String::from_utf8(made.body).unwrap());
        text(&made, "id").to_string()
    }
}

#[test]
fn a_post_is_made_without_a_plan_a_review_or_a_pull_request_and_waits_for_approval() {
    let bench = bench("post");
    bench.draws();
    let id = bench.asks("A post of the iced coffee", &bench.shop());
    let card = bench.rests(&id);
    assert_eq!(
        (made(&card), card.text("column")),
        (Some("image"), "review")
    );
    let stays: Vec<_> = list(&card.0, "stays")
        .iter()
        .map(|stay| text(stay, "column"))
        .collect();
    assert_eq!(stays, ["backlog", "working", "review"]);
    assert!(card.0.get("gate").is_none() && card.0.get("pull") == Some(&json::Value::Null));
    let round = &rounds(&card)[0];
    assert_eq!(text(round, "caption"), "Cold\n#cold");
    assert_eq!(text(&list(round, "files")[0], "name"), "The glass");
    let log = bench.folder.read("log");
    assert!(
        log.contains("This task asks for a finished image."),
        "{log}"
    );
    assert!(log.contains("/results/`") && log.contains("--permission-mode accept_edits"));
    assert!(!log.contains("ExitPlanMode"));
    assert!(bench.folder.read("asked").contains(r#""project":"Shop""#));
    let deliver = format!("POST /api/cards/{id}/deliver");
    assert_eq!(reply(&bench.board, &ana(), (&deliver, "{}")).status, 409);
    let done = format!("POST /api/cards/{id}/move");
    let body = r#"{"column":"done"}"#;
    assert_eq!(reply(&bench.board, &ana(), (&done, body)).status, 200);
    assert_eq!(rounds(&bench.board.flow.card(&id).unwrap()).len(), 1);
}

#[test]
fn a_change_makes_a_new_version_and_the_ones_before_stay() {
    let bench = bench("again");
    bench.draws();
    let id = bench.asks("A post", "");
    bench.rests(&id);
    bench.says(&id, "warmer colours");
    let card = bench.board.flow.card(&id).unwrap();
    assert_eq!((rounds(&card).len(), card.text("column")), (2, "review"));
    fs::remove_file(bench.folder.0.join("work")).unwrap();
    bench.says(&id, "thanks");
    let card = bench.board.flow.card(&id).unwrap();
    assert_eq!(rounds(&card).len(), 2, "the same files are no new version");
    let shelf = folder(&bench.board.flow.data, &id);
    assert_eq!(fs::read_dir(&shelf).unwrap().count(), 4);
    let gone = format!("DELETE /api/cards/{id}");
    assert_eq!(reply(&bench.board, &ana(), (&gone, "{}")).status, 200);
    assert!(!shelf.exists());
}

#[test]
fn a_change_asked_with_build_full_waits_in_build_and_then_makes_its_version() {
    let bench = bench("full");
    bench.draws();
    let id = bench.asks("A readme", "");
    assert!(bench.rests(&id).is("column", "review"));
    let holder = crowded(&bench.board);
    let line = format!("POST /api/cards/{id}/message");
    let body = r#"{"text":"a video, not a picture"}"#;
    assert_eq!(reply(&bench.board, &ana(), (&line, body)).status, 200);
    let card = bench.board.flow.card(&id).unwrap();
    assert!(card.is("column", "working") && at(1)(&card.0));
    assert!(bench.board.flow.stopped(&id));
    assert!(bench.board.flow.card(&id).unwrap().is("column", "review"));
    assert_eq!(reply(&bench.board, &ana(), (&line, body)).status, 200);
    assert!(bench.board.flow.card(&id).unwrap().is("column", "working"));
    emptied(&bench.board, &holder);
    let card = bench.rests(&id);
    assert_eq!((rounds(&card).len(), card.text("column")), (2, "review"));
}

#[test]
fn a_piece_reaches_whoever_sees_the_task_as_words_and_only_by_a_name_it_holds() {
    let bench = bench("served");
    bench.draws();
    let id = bench.asks("A post", "");
    let card = bench.rests(&id);
    let name = names(rounds(&card))[0].clone();
    let get = |who: &Person, name: &str| {
        let line = format!("GET /api/cards/{id}/piece?name={name}");
        reply(&bench.board, who, (&line, ""))
    };
    let served = get(&person("bia", Role::Viewer, false), &name);
    assert_eq!(
        (served.status, served.kind),
        (200, "text/plain;charset=utf-8")
    );
    assert!(served.body.starts_with(b"<svg"));
    assert_eq!(get(&person("bia", Role::Viewer, true), &name).status, 404);
    for other in ["../../cards.json", "..%2F..%2Fcards.json", ""] {
        assert_eq!(get(&ana(), other).status, 404);
    }
}

#[test]
fn a_request_nobody_could_tell_is_code_as_before() {
    let bench = bench("unsure");
    let id = bench.asks("Something", "");
    let card = bench.rests(&id);
    assert_eq!((made(&card), card.text("column")), (None, "planning"));
    let log = bench.folder.read("log");
    assert!(log.contains("present it with ExitPlanMode"));
    assert!(log.contains("call TaskResult with that kind and no files"));
    bench.folder.write("kind", "poster; image");
    let id = bench.asks("Something else", "");
    assert_eq!(made(&bench.rests(&id)), None);
}

#[test]
fn the_agent_turns_a_task_into_what_the_person_says_it_is_and_never_back_and_forth() {
    let bench = bench("turned");
    bench.folder.write("kind", "code");
    bench.folder.write("call", r#"{"kind":"document"}"#);
    let id = bench.asks("The launch plan", "");
    let start = Instant::now();
    while !bench.folder.read("log").contains("a finished document") {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
    let card = bench.rests(&id);
    assert_eq!(
        (made(&card), card.text("column")),
        (Some("document"), "working")
    );
    bench.folder.write("call", r#"{"kind":"code"}"#);
    bench.board.flow.store.change(&id, |card| {
        let at = spoken(card) as f64;
        card.set("makingAt", json::Value::Number(at + 1.0));
    });
    bench.says(&id, "no, I want it in the app");
    let card = bench.rests(&id);
    assert_eq!(
        (made(&card), card.text("column")),
        (Some("document"), "working")
    );
    bench.says(&id, "in the app, as a page");
    let card = bench.rests(&id);
    assert_eq!((made(&card), card.text("column")), (None, "planning"));
}

#[test]
fn a_result_outside_its_folder_behind_a_link_or_of_another_type_is_not_kept() {
    let bench = bench("away");
    bench.folder.write(
        "secret.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1 1\"/>",
    );
    bench.folder.write("kind", "image");
    let id = bench.asks("A post", "");
    let root = bench.rests(&id).text("worktree").to_string();
    let secret = bench.folder.0.join("secret.svg");
    let results = Path::new(&root).join("results");
    fs::create_dir_all(&results).unwrap();
    symlink(&secret, results.join("link.svg")).unwrap();
    fs::copy(&secret, Path::new(&root).join("beside.svg")).unwrap();
    fs::write(results.join("run.svg"), "<svg><script/></svg>").unwrap();
    let elsewhere = secret.to_string_lossy();
    let paths = [
        "results/link.svg",
        "beside.svg",
        "results/../beside.svg",
        "results/run.svg",
        "results",
        &elsewhere,
    ];
    for path in paths {
        let call = format!(r#"{{"kind":"image","files":[{{"path":"{path}"}}]}}"#);
        bench.folder.write("call", &call);
        bench.says(&id, "again");
        let card = bench.board.flow.card(&id).unwrap();
        assert!(rounds(&card).is_empty(), "{path}");
        let last = card.items().last().unwrap();
        assert!(text(last, "text").contains("not kept"), "{path}");
        assert_eq!(text(last, "about"), "fail");
    }
    fs::remove_dir_all(&results).unwrap();
    symlink(&bench.folder.0, &results).unwrap();
    let call = r#"{"kind":"image","files":[{"path":"results/secret.svg"}]}"#;
    bench.folder.write("call", call);
    bench.says(&id, "again");
    assert!(rounds(&bench.board.flow.card(&id).unwrap()).is_empty());
}

#[test]
fn only_the_latest_versions_are_kept_and_the_cost_of_asking_counts() {
    let bench = bench("rounds");
    bench.draws();
    let id = bench.asks("A post", "");
    let card = bench.rests(&id);
    let cost = card.0.get("spent").and_then(|spent| spent.get("cost"));
    assert_eq!(cost.and_then(json::Value::as_f64), Some(0.6));
    for turn in 0..12 {
        bench.says(&id, &format!("again {turn}"));
    }
    let card = bench.board.flow.card(&id).unwrap();
    assert_eq!(rounds(&card).len(), 12);
    let shelf = folder(&bench.board.flow.data, &id);
    assert_eq!(fs::read_dir(shelf).unwrap().count(), 24);
    assert!(whole(&rounds(&card)[0], "at").is_some());
}
