use super::{STUCK, refused};
use crate::board::Asked;
use crate::card::{Card, item, spoken};
use crate::events::Folded;
use crate::people::Person;
use crate::runner::Ended;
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
[ "$1" = "probe" ] || exec cat > /dev/null
printf '%s %s\n' "$*" "$(pwd -P)" >> "$DIR/line"
[ -f "$DIR/hang" ] && exec sleep 60
cat "$DIR/answer"
"##;
const REFUSED: &str = r#"{"type":"probe","write":"blocked here","run":"no sandbox"}"#;
const FREE: &str = r#"{"type":"probe","write":null,"run":null}"#;

fn tool(name: &str, status: &str) -> Value {
    item(
        "tool",
        vec![("name", string(name)), ("status", string(status))],
    )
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

struct Bench {
    folder: Scratch,
    board: Arc<Board>,
    id: String,
}

impl Bench {
    fn new(name: &str, items: &[Value]) -> Bench {
        let folder = Scratch::new(name);
        folder.write("bin/agent", PROGRAM);
        folder.write("work/a", "");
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
            people: Arc::new(Folk::with(&[("ana", Role::Admin)])),
        })
        .unwrap();
        let bench = Bench {
            id: String::new(),
            folder,
            board,
        };
        let made = bench.call("POST /api/cards", r#"{"title":"Ship it"}"#).1;
        let id = text(&made, "id").to_string();
        let work = bench.folder.0.join("work").to_string_lossy().into_owned();
        bench.board.flow.store.change(&id, |card| {
            card.say("worktree", &work);
            card.say("column", "planning");
            items.iter().for_each(|each| card.push(each.clone()));
        });
        Bench { id, ..bench }
    }

    fn call(&self, line: &str, body: &str) -> (u16, Value) {
        let (method, path) = line.split_once(' ').unwrap();
        let path = path.replace(":id", &self.id);
        let body = crate::testing::modeled((method, &path), body);
        let asked = Asked {
            method,
            path: &path,
            query: "",
            body: body.as_bytes(),
        };
        let ana = Person {
            id: "ana".to_string(),
            name: "Ana".to_string(),
            role: Role::Admin,
            alone: false,
        };
        let reply = self.board.answer(&asked, &ana);
        let told = parsed(&String::from_utf8(reply.body).unwrap());
        (reply.status, told)
    }

    fn card(&self) -> Card {
        self.board.flow.card(&self.id).unwrap()
    }

    fn presents(&self, plan: &str) {
        let ended = Ended {
            folded: Folded {
                plan: Some(plan.to_string()),
                ..Folded::default()
            },
            ..Ended::default()
        };
        self.board.flow.planned(&self.card(), &ended);
    }

    fn stuck(&self) -> Value {
        self.card().0.get(STUCK).cloned().unwrap_or(Value::Null)
    }

    fn waits(&self, ready: impl Fn() -> bool) {
        let start = Instant::now();
        while !ready() {
            assert!(start.elapsed() < Duration::from_secs(20), "never came");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

const PLAN: &str = "# Ship\n\n1. One\n2. Two\n";

#[test]
fn a_plan_made_after_a_refusal_says_what_does_not_work_until_a_new_check_passes() {
    let bench = Bench::new("stuck", &[tool("Write", "failed")]);
    bench.folder.write("answer", REFUSED);
    bench.presents(PLAN);
    bench.waits(|| bench.stuck() != Value::Null);
    assert_eq!(text(&bench.stuck(), "write"), "blocked here");
    assert_eq!(text(&bench.stuck(), "run"), "no sandbox");
    let line = bench.folder.read("line");
    let work = format!("{}/work", bench.folder.text());
    assert_eq!(line.trim(), format!("probe --trust-workspace {work}"));
    bench.folder.write("answer", FREE);
    let (status, told) = bench.call("POST /api/cards/:id/probe", "");
    assert_eq!(status, 200);
    assert_eq!(told.get(STUCK), Some(&Value::Null));
    assert_eq!(bench.stuck(), Value::Null);
}

#[test]
fn a_refusal_the_folder_does_not_explain_and_a_plan_without_one_warn_of_nothing() {
    let bench = Bench::new("fine", &[tool("Bash", "failed")]);
    bench.folder.write("answer", FREE);
    bench.presents(PLAN);
    bench.waits(|| !bench.folder.read("line").is_empty());
    assert_eq!(bench.stuck(), Value::Null);
    let quiet = Bench::new("quiet", &[tool("Read", "failed"), tool("Bash", "done")]);
    quiet.folder.write("answer", REFUSED);
    quiet.presents(PLAN);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(quiet.folder.read("line"), "");
    let mut card = Card::blank("c", Vec::new());
    card.push(tool("Edit", "failed"));
    assert!(refused(&card));
    card.push(item("plan", Vec::new()));
    card.push(spoken("user", "again"));
    assert!(!refused(&card));
}

#[test]
fn accepting_or_a_new_plan_clears_the_warning_and_a_silent_check_keeps_it() {
    let bench = Bench::new("cleared", &[tool("Write", "failed")]);
    bench.folder.write("answer", REFUSED);
    bench.presents(PLAN);
    bench.waits(|| bench.stuck() != Value::Null);
    bench.folder.write("answer", "");
    assert!(bench.call("POST /api/cards/:id/probe", "").0 >= 400);
    assert_eq!(text(&bench.stuck(), "run"), "no sandbox");
    bench.folder.write("hang", "");
    let start = Instant::now();
    let brief = Duration::from_millis(200);
    assert!(bench.board.flow.probed(&bench.id, brief).is_err());
    assert!(start.elapsed() < Duration::from_secs(20));
    bench.presents("# Ship\n\n1. Three\n");
    assert_eq!(bench.stuck(), Value::Null);
    let set = |card: &mut Card| card.set(STUCK, parsed(r#"{"run":"x"}"#));
    bench.board.flow.store.change(&bench.id, set);
    assert_eq!(
        bench
            .call("POST /api/cards/:id/plan", r#"{"choice":"accept"}"#)
            .0,
        200
    );
    assert_eq!(bench.stuck(), Value::Null);
    assert!(bench.call("POST /api/cards/:id/probe", "").0 >= 400);
}
