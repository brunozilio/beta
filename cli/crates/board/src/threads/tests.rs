use crate::board::Asked;
use crate::people::Person;
use crate::testing::{Folk, Scratch, environment, parsed, repository};
use crate::value::{list, text};
use crate::{Board, Heard, Opening};
use access::Role;
use json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::{Duration, Instant};

const AGENT: &str = "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$LOG\"\nwhile IFS= read -r line; do printf '%s\\n' \"$line\" >> \"$LOG\"; done\n";

struct Ids;

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "a".repeat(length)
    }

    fn uuid(&self) -> String {
        static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        format!("{count:08x}-0000-4000-8000-000000000000")
    }
}

struct Bench {
    folder: Scratch,
    board: Arc<Board>,
    id: String,
    tree: String,
}

fn person(id: &str, role: Role) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_uppercase(),
        role,
        alone: false,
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
        let fields: Vec<String> = fields
            .iter()
            .map(|(name, value)| format!(" {name}={value}"))
            .collect();
        writeln!(file, "{} {did}{}", person.id, fields.concat()).unwrap();
    })
}

fn bench(name: &str) -> Bench {
    let folder = Scratch::new(name);
    folder.write("bin/agent", AGENT);
    fs::set_permissions(
        folder.0.join("bin/agent"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let mut environment = environment();
    environment.push((
        "LOG".to_string(),
        folder.0.join("log").to_string_lossy().into_owned(),
    ));
    let board = Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("bin/agent"),
        workspace: folder.0.clone(),
        environment,
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Ids),
        noted: noted(&folder),
        people: Arc::new(Folk::with(&[("ana", Role::Admin)])),
    })
    .unwrap();
    let tree = folder.0.join("tree");
    repository(&tree);
    fs::write(tree.join("a.ts"), "one\ntwo\n").unwrap();
    let tree = tree.to_string_lossy().into_owned();
    let (_, made) = call(
        &board,
        &person("olga", Role::Operator),
        ("POST /api/cards", r#"{"title":"Cart"}"#),
    );
    let id = text(&made, "id").to_string();
    board.flow.store.change(&id, |card| {
        card.say("worktree", &tree);
        card.set(
            "trees",
            parsed(&format!(
                r#"[{{"name":"","path":"{tree}","base":"HEAD","pull":null}}]"#
            )),
        );
    });
    Bench {
        folder,
        board,
        id,
        tree,
    }
}

fn call(board: &Board, who: &Person, (line, body): (&str, &str)) -> (u16, Value) {
    let (method, path) = line.split_once(' ').unwrap();
    let body = crate::testing::modeled((method, path), body);
    let asked = Asked {
        method,
        path,
        query: "",
        body: body.as_bytes(),
    };
    let reply = board.answer(&asked, who);
    (
        reply.status,
        parsed(&String::from_utf8(reply.body).unwrap()),
    )
}

impl Bench {
    fn says(&self, who: &Person, (method, action): (&str, &str), body: &str) -> (u16, Value) {
        let store = &self.board.flow.store;
        store.edit(&self.id, |card| card.set("owner", Value::Null));
        call(
            &self.board,
            who,
            (&format!("{method} /api/cards/{}/{action}", self.id), body),
        )
    }

    fn threads(&self) -> Vec<Value> {
        let card = self.board.flow.store.get(&self.id).unwrap();
        list(&card.0, "threads").to_vec()
    }

    fn opened(&self, who: &Person) -> (String, String) {
        let body = r#"{"path":"a.ts","side":"new","line":2,"text":"Off by default"}"#;
        let (status, card) = self.says(who, ("POST", "threads"), body);
        assert_eq!(status, 200, "{}", card.to_json());
        let thread = list(&card, "threads").last().unwrap().clone();
        let comment = text(&list(&thread, "comments")[0], "id").to_string();
        (text(&thread, "id").to_string(), comment)
    }
}

fn waited(ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn approvers_and_operators_talk_on_the_code_and_a_viewer_only_reads() {
    let bench = bench("talk-roles");
    let (ivo, olga, bia) = (
        person("ivo", Role::Approver),
        person("olga", Role::Operator),
        person("bia", Role::Viewer),
    );
    let mut stream = bench.board.listen(bia.clone(), "");
    let body = r#"{"path":"a.ts","side":"new","line":2,"text":"Off by default"}"#;
    assert_eq!(bench.says(&bia, ("POST", "threads"), body).0, 403);
    let (thread, comment) = bench.opened(&ivo);
    let reply = format!(r#"{{"thread":"{thread}","text":"Agreed"}}"#);
    assert_eq!(bench.says(&olga, ("POST", "comments"), &reply).0, 200);
    assert_eq!(bench.says(&bia, ("POST", "comments"), &reply).0, 403);
    let react = format!(r#"{{"thread":"{thread}","comment":"{comment}","kind":"eyes"}}"#);
    assert_eq!(bench.says(&bia, ("POST", "reactions"), &react).0, 403);
    assert_eq!(bench.says(&olga, ("POST", "reactions"), &react).0, 200);
    let (_, state) = call(&bench.board, &bia, ("GET /api/state", ""));
    let seen = list(&state, "cards")
        .iter()
        .find(|card| text(card, "id") == bench.id)
        .unwrap()
        .clone();
    let comments = list(&list(&seen, "threads")[0], "comments").to_vec();
    assert_eq!(comments.len(), 2);
    assert_eq!(text(comments[1].get("by").unwrap(), "name"), "OLGA");
    let mut heard = String::new();
    while let Heard::Said(text) = stream.next(Duration::from_millis(200)) {
        heard.push_str(&text);
    }
    assert!(
        heard.contains("Agreed") && heard.contains("\"eyes\""),
        "{heard}"
    );
    bench.board.stop();
}

#[test]
fn a_thread_must_sit_on_a_changed_line_with_plain_bounded_words() {
    let bench = bench("talk-anchor");
    let ivo = person("ivo", Role::Approver);
    for (body, status) in [
        (
            r#"{"path":"a.ts","side":"new","line":1,"text":"Keep"}"#,
            409,
        ),
        (
            r#"{"path":"b.ts","side":"new","line":2,"text":"Keep"}"#,
            409,
        ),
        (
            r#"{"path":"a.ts","side":"left","line":2,"text":"Keep"}"#,
            400,
        ),
        (
            r#"{"path":"a.ts","side":"new","line":0,"text":"Keep"}"#,
            400,
        ),
        (r#"{"path":"a.ts","side":"new","line":2,"text":"  "}"#, 400),
        (r#"{"path":"a.ts","side":"new","line":2}"#, 400),
    ] {
        assert_eq!(
            bench.says(&ivo, ("POST", "threads"), body).0,
            status,
            "{body}"
        );
    }
    let long = format!(
        r#"{{"path":"a.ts","side":"new","line":2,"text":"{}"}}"#,
        "a".repeat(4001)
    );
    assert_eq!(bench.says(&ivo, ("POST", "threads"), &long).0, 400);
    assert!(bench.threads().is_empty());
    bench.opened(&ivo);
    let thread = &bench.threads()[0];
    assert_eq!(
        (text(thread, "code"), thread.get("outdated")),
        ("two", Some(&Value::Bool(false)))
    );
    bench.board.stop();
}

#[test]
fn a_thread_whose_line_changes_is_outdated_when_the_diff_is_looked_at_and_never_lost() {
    let bench = bench("talk-outdated");
    bench.opened(&person("ivo", Role::Approver));
    let look = |bench: &Bench| {
        bench
            .says(&person("bia", Role::Viewer), ("GET", "diff"), "")
            .0
    };
    fs::write(format!("{}/a.ts", bench.tree), "zero\none\ntwo\n").unwrap();
    assert_eq!(look(&bench), 200);
    let thread = bench.threads()[0].clone();
    assert_eq!(
        (crate::value::whole(&thread, "line"), thread.get("outdated")),
        (Some(3), Some(&Value::Bool(false)))
    );
    fs::write(format!("{}/a.ts", bench.tree), "one\nthree\n").unwrap();
    look(&bench);
    let thread = bench.threads()[0].clone();
    assert_eq!(thread.get("outdated"), Some(&Value::Bool(true)));
    assert_eq!(list(&thread, "comments").len(), 1);
    bench.board.stop();
}

#[test]
fn only_the_author_changes_a_comment_and_resolving_is_noted_with_who_but_never_the_words() {
    let bench = bench("talk-author");
    let (ivo, olga) = (
        person("ivo", Role::Approver),
        person("olga", Role::Operator),
    );
    let (thread, comment) = bench.opened(&ivo);
    let edit =
        format!(r#"{{"thread":"{thread}","comment":"{comment}","text":"Off unless asked"}}"#);
    assert_eq!(bench.says(&olga, ("PATCH", "comments"), &edit).0, 403);
    assert_eq!(bench.says(&ivo, ("PATCH", "comments"), &edit).0, 200);
    let resolve = format!(r#"{{"thread":"{thread}","resolved":true}}"#);
    let (_, card) = bench.says(&olga, ("POST", "resolve"), &resolve);
    let resolved = list(&card, "threads")[0].get("resolved").unwrap().clone();
    assert_eq!(text(resolved.get("by").unwrap(), "id"), "olga");
    let reopen = format!(r#"{{"thread":"{thread}","resolved":false}}"#);
    let (_, card) = bench.says(&ivo, ("POST", "resolve"), &reopen);
    assert_eq!(
        list(&card, "threads")[0].get("resolved"),
        Some(&Value::Null)
    );
    let gone = format!(r#"{{"thread":"{thread}","comment":"{comment}"}}"#);
    assert_eq!(bench.says(&olga, ("DELETE", "comments"), &gone).0, 403);
    assert_eq!(bench.says(&ivo, ("DELETE", "comments"), &gone).0, 200);
    assert!(bench.threads().is_empty());
    let acts = bench.folder.read("acts");
    for line in [
        "ivo thread open".to_string(),
        format!("olga comment edit refused thread={thread}"),
        format!("olga thread resolve thread={thread}"),
        format!("ivo thread reopen thread={thread}"),
        format!("ivo comment remove thread={thread} comment={comment}"),
    ] {
        assert!(acts.contains(&line), "{line}\n{acts}");
    }
    assert!(!acts.contains("Off"));
    bench.board.stop();
}

#[test]
fn an_operator_sends_the_new_open_threads_to_the_agent_once_until_someone_replies() {
    let bench = bench("talk-send");
    let (ivo, olga) = (
        person("ivo", Role::Approver),
        person("olga", Role::Operator),
    );
    assert_eq!(bench.says(&olga, ("POST", "notes"), "{}").0, 400);
    let (thread, _) = bench.opened(&ivo);
    assert_eq!(bench.says(&ivo, ("POST", "notes"), "{}").0, 403);
    let (status, card) = bench.says(&olga, ("POST", "notes"), r#"{"requested":true}"#);
    assert_eq!(status, 200, "{}", card.to_json());
    assert_eq!(
        crate::value::whole(&list(&card, "threads")[0], "sent"),
        Some(1)
    );
    waited(|| bench.folder.read("log").contains("a.ts, line 2:"));
    let log = bench.folder.read("log");
    assert!(
        log.contains("Changes are requested") && log.contains("IVO: Off by default"),
        "{log}"
    );
    assert_eq!(bench.says(&olga, ("POST", "notes"), "{}").0, 400);
    let reply = format!(r#"{{"thread":"{thread}","text":"Also the label"}}"#);
    bench.says(&olga, ("POST", "comments"), &reply);
    assert_eq!(bench.says(&olga, ("POST", "notes"), "{}").0, 200);
    assert!(
        bench
            .folder
            .read("acts")
            .contains("olga review request changes")
    );
    bench.board.stop();
}
