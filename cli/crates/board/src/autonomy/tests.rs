use super::{FIXES, MERGES, OFF, TRIES, level, merges, passes, tries};
use crate::card::{Card, item, spoken};
use crate::opinion::print;
use crate::projects::Project;
use crate::testing::{Folk, Scratch, environment, parsed, repository};
use crate::trouble::{CHECKS, CONFLICT, noticed};
use crate::value::{list, set, string, text, within};
use crate::{Board, Opening, syncing, tasks};
use access::Role;
use json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::{Duration, Instant};

const ID: &str = "0000000c-0000-4000-8000-000000000000";
const GH: &str = r##"#!/bin/sh
echo "gh $*" >> "$DIR/gh.log"
said() { cat "$DIR/$1" 2>/dev/null || echo "$2"; }
case "$1 $2" in
  "repo view") echo '{"viewerDefaultMergeMethod":"SQUASH"}' ;;
  "pr view") echo '{"url":"https://g/7","number":7,"state":"'$(said state OPEN)'","mergeable":"'$(said mergeable MERGEABLE)'","mergeStateStatus":"'$(said ready CLEAN)'","headRefOid":"'$(cat "$DIR/head" 2>/dev/null || git -C "$DIR/tree" rev-parse HEAD)'","latestReviews":['$(said reviews)'],"statusCheckRollup":['$(said checks '{"name":"unit","conclusion":"SUCCESS"}')']}' ;;
  "pr merge")
    [ -f "$DIR/refuse" ] && { echo "not allowed to merge" >&2; exit 1; }
    echo MERGED > "$DIR/state" ;;
esac
"##;
const AGENT: &str = r##"#!/bin/sh
case "$1" in title | priority | kind) exec cat > /dev/null ;; esac
said() { printf '%s\n' "$1"; }
finish() {
  said '{"type":"result","text":"'"$1"'","session":"s-1","usage":{"cost":0.1},"duration_ms":5}'
  said '{"type":"done","ok":true}'
}
case "$*" in
  *"--agent quality_reviewer"*)
    IFS= read -r line
    echo read >> "$DIR/reader.log"
    finish '{\"findings\":[],\"risk\":{\"context\":1,\"iteration\":1,\"review\":1,\"rollout\":2,\"why\":\"Only a label\"}}'
    exit 0 ;;
esac
merged() {
  rm "$DIR/works"
  cd "$DIR/tree" || exit 1
  git merge --quiet origin/main > /dev/null 2>&1 || {
    printf 'theirs\nours\n' > a.ts
    git add a.ts && git commit --quiet -m merge
  }
  echo MERGEABLE > "$DIR/mergeable"
  finish Resolved
}
said '{"type":"menu","entries":[],"arguments":{"model":[{"name":"a:one"},{"name":"b:one"}]}}'
printf '%s\n' "$*" >> "$DIR/agent.log"
case "$*" in *"git merge"*) [ -f "$DIR/works" ] && merged ;; esac
while IFS= read -r line; do
  printf '%s\n' "$line" >> "$DIR/agent.log"
  case "$line" in *"git merge"*) [ -f "$DIR/works" ] && merged ;; esac
done
"##;
const LOW: &str = r#"{"needs":false,"line":"C1 I1 R1 K1 = 4, autonomous"}"#;
const HIGH: &str = r#"{"needs":true,"line":"C1 I1 R2 K1 = 5, guided"}"#;

struct Ids;

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "a".repeat(length)
    }

    fn uuid(&self) -> String {
        "0000000d-0000-4000-8000-000000000000".to_string()
    }
}

struct Bench {
    folder: Scratch,
    board: Arc<Board>,
}

fn opened(folder: &Scratch) -> Arc<Board> {
    for (name, script) in [("bin/gh", GH), ("bin/agent", AGENT)] {
        folder.write(name, script);
        fs::set_permissions(folder.0.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut environment = environment();
    let path = format!("{}/bin:{}", folder.text(), environment[0].1);
    environment.push(("PATH".to_string(), path));
    environment.push(("DIR".to_string(), folder.text()));
    let path = folder.0.join("acts");
    let noted = move |person: &crate::Person, did: &str, fields: &[(&str, &str)]| {
        let mut options = fs::OpenOptions::new();
        let mut file = options.append(true).create(true).open(&path).unwrap();
        let fields: Vec<String> = fields.iter().map(|(n, v)| format!(" {n}={v}")).collect();
        writeln!(file, "{} {did}{}", person.id, fields.concat()).unwrap();
    };
    Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("bin/agent"),
        workspace: folder.0.clone(),
        environment,
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Ids),
        noted: Arc::new(noted),
        people: Arc::new(Folk::with(&[("ana", Role::Admin)])),
    })
    .unwrap()
}

fn bench(name: &str, autonomy: &str, risk: &str) -> Bench {
    let folder = Scratch::new(name);
    let board = opened(&folder);
    let tree = folder.0.join("tree");
    repository(&tree);
    let programs = crate::testing::programs();
    for line in [
        &["git", "checkout", "--quiet", "-b", "task"][..],
        &["git", "commit", "--quiet", "--allow-empty", "-m", "more"],
    ] {
        assert!(programs.run(line, &tree).ok);
    }
    let head = syncing::head(&programs, &tree).trim().to_string();
    let squad = format!(r#"{{"id":"shop","name":"Shop","folders":[],"autonomy":"{autonomy}"}}"#);
    board.flow.projects.put(Project(parsed(&squad))).unwrap();
    let path = tree.to_string_lossy();
    let mut card = Card::blank(
        ID,
        vec![("title", string("Ship")), ("column", string("review"))],
    );
    card.say("project", "shop");
    card.say("model", "a:one");
    card.say("worktree", &path);
    card.set("trees", parsed(&format!(
        r#"[{{"name":"","path":"{path}","repo":"{path}","branch":"task","base":"main","pull":{{"number":7,"state":"OPEN","head":"{head}"}}}}]"#
    )));
    let now = print(&tasks::changes(&board.flow.programs, &card));
    card.set("gate", parsed(&format!(r#"{{"print":"{now}"}}"#)));
    card.set(
        "opinion",
        parsed(&format!(
            r#"{{"id":"o","state":"done","print":"{now}","left":0,"findings":[],"risk":{risk}}}"#
        )),
    );
    board.flow.store.add(card, true);
    Bench { folder, board }
}

impl Bench {
    fn judged(card: &mut Card) {
        if let Some(opinion) = within(&mut card.0, "opinion") {
            set(opinion, "risk", parsed(HIGH));
        }
    }

    fn card(&self) -> Card {
        self.board.flow.store.get(ID).unwrap()
    }

    fn head(&self) -> String {
        let tree = self.folder.0.join("tree");
        let head = syncing::head(&crate::testing::programs(), &tree);
        head.trim().to_string()
    }

    fn runs(&self, folder: &str, line: &[&str]) {
        let ran = crate::testing::programs().run(line, &self.folder.0.join(folder));
        assert!(ran.ok, "{line:?} {}", ran.err);
    }

    fn looks(&self) {
        let flow = &self.board.flow;
        flow.delivery.looked(flow, &self.card());
        flow.presses_on(ID);
    }

    fn merges(&self) -> usize {
        self.folder.read("gh.log").matches("gh pr merge").count()
    }

    fn notes(&self, what: &str) -> Vec<String> {
        let card = self.card();
        let own = card.items().iter().filter(|item| super::own(item, what));
        own.map(|item| text(item, "text").to_string()).collect()
    }

    fn rests(&self) {
        waited(|| !self.board.flow.errands.on(ID));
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
fn a_low_risk_goes_in_alone_once_only_the_commit_that_was_read_and_tested() {
    let bench = bench("alone-low", "", LOW);
    bench.looks();
    bench.looks();
    waited(|| bench.card().is("column", "done"));
    bench.rests();
    assert_eq!(bench.merges(), 1);
    let log = bench.folder.read("gh.log");
    let head = bench.head();
    let line = format!("gh pr merge 7 --squash --match-head-commit {head}");
    assert!(log.contains(&line), "{log}");
    let said = "Merged without a review, the risk is low: C1 I1 R1 K1 = 4, autonomous";
    assert_eq!(bench.notes(MERGES), [said]);
    let acts = bench.folder.read("acts");
    let act = "server task merge task=0000000c-0000-4000-8000-000000000000 method=squash risk=C1";
    assert!(acts.contains(act), "{acts}");
    bench.board.stop();
}

#[test]
fn anything_but_a_low_risk_read_clean_waits_for_a_person() {
    let bench = bench("alone-high", MERGES, LOW);
    let store = &bench.board.flow.store;
    let high = Bench::judged as fn(&mut Card);
    for change in [
        high,
        |card| card.set("opinion", Value::Null),
        |card| card.set("gate", parsed(r#"{"print":"other"}"#)),
        |card| card.say("state", "failed"),
        |card| card.set("queueHeld", Value::Bool(true)),
    ] {
        let before = bench.card();
        store.change(ID, change);
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), 0);
        store.change(ID, |card| *card = before);
    }
    assert!(bench.card().is("column", "review"));
    bench.looks();
    waited(|| bench.merges() == 1);
    bench.rests();
    bench.board.stop();
}

#[test]
fn a_pull_request_github_would_hold_or_a_person_is_talking_about_waits() {
    let bench = bench("alone-held", MERGES, LOW);
    for (file, said, back) in [
        ("checks", "", r#"{"conclusion":"SUCCESS"}"#),
        (
            "checks",
            r#"{"status":"QUEUED"}"#,
            r#"{"conclusion":"SUCCESS"}"#,
        ),
        (
            "checks",
            r#"{"conclusion":"STALE"}"#,
            r#"{"conclusion":"SUCCESS"}"#,
        ),
        (
            "checks",
            r#"{"conclusion":"SKIPPED"}"#,
            r#"{"conclusion":"SUCCESS"}"#,
        ),
        ("ready", "BLOCKED", "CLEAN"),
        ("mergeable", "UNKNOWN", "MERGEABLE"),
        (
            "reviews",
            r#"{"author":{"login":"bia"},"state":"CHANGES_REQUESTED"}"#,
            "",
        ),
    ] {
        bench.folder.write(file, said);
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), 0, "{file} {said}");
        bench.folder.write(file, back);
    }
    let thread = r#"[{"id":"t","path":"a.ts","comments":[{"id":"c","text":"Why?"}]}]"#;
    let store = &bench.board.flow.store;
    store.change(ID, |card| card.set("threads", parsed(thread)));
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    store.change(ID, |card| card.set("threads", Value::Null));
    bench.looks();
    waited(|| bench.merges() == 1);
    bench.rests();
    bench.board.stop();
}

#[test]
fn a_change_nobody_read_never_goes_in() {
    let bench = bench("alone-moved", MERGES, LOW);
    bench.folder.write("head", &"b".repeat(40));
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    bench.folder.write("head", &bench.head());
    fs::write(bench.folder.0.join("tree/a.ts"), "one\ntwo\n").unwrap();
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    assert!(!merges(&bench.card()));
    bench.board.stop();
}

#[test]
fn a_merge_github_refuses_is_told_and_left_to_the_person() {
    let bench = bench("alone-refused", MERGES, LOW);
    bench.folder.write("refuse", "");
    for _ in 0..3 {
        bench.looks();
        bench.rests();
    }
    assert_eq!(bench.merges(), 1);
    let notes = bench.notes(MERGES);
    assert!(notes[0].starts_with("The merge waits for you") && notes[0].contains("not allowed"));
    assert!(bench.card().is("column", "review"));
    bench.board.stop();
}

#[test]
fn a_conflict_is_handed_to_the_agent_and_after_two_tries_to_the_person() {
    let bench = bench("alone-conflict", FIXES, HIGH);
    bench.folder.write("mergeable", "CONFLICTING");
    let store = &bench.board.flow.store;
    for at in 1..=TRIES + 1 {
        bench.looks();
        bench.looks();
        let tried = at.min(TRIES);
        assert_eq!(bench.notes(CONFLICT).len(), tried);
        let fixing = bench.card().0.get("fixing").cloned().unwrap_or(Value::Null);
        assert_eq!(text(&fixing, "what") == CONFLICT, at <= TRIES);
        bench.rests();
        store.change(ID, |card| {
            card.set("fixing", Value::Null);
            card.set("starting", Value::Null);
            card.set("lane", Value::Null);
            card.set("due", Value::Null);
            card.say("column", "review");
            card.say("state", "idle");
        });
    }
    let acts = bench.folder.read("acts");
    assert_eq!(acts.matches("server task fix").count(), TRIES, "{acts}");
    store.change(ID, |card| card.push(spoken("user", "Try again")));
    assert_eq!(tries(&bench.card(), CONFLICT), 0);
    assert_eq!(bench.merges(), 0);
    bench.board.stop();
}

#[test]
fn a_squad_that_turned_it_off_and_a_task_with_no_squad_are_left_alone() {
    for (name, autonomy, project) in [
        ("alone-off", OFF, "shop"),
        ("alone-fix", FIXES, "shop"),
        ("alone-none", MERGES, ""),
    ] {
        let bench = bench(name, autonomy, LOW);
        let store = &bench.board.flow.store;
        store.change(ID, |card| card.say("project", project));
        bench.looks();
        if autonomy != FIXES {
            bench.folder.write("mergeable", "CONFLICTING");
            bench.looks();
        }
        bench.rests();
        assert_eq!(bench.merges(), 0, "{name}");
        assert!(bench.notes(CONFLICT).is_empty(), "{name}");
        bench.board.stop();
    }
}

#[test]
fn at_most_two_fixes_run_by_themselves_at_the_same_time() {
    let bench = bench("alone-busy", MERGES, HIGH);
    let store = &bench.board.flow.store;
    for id in ["one", "two"] {
        let mut busy = Card::blank(id, vec![("state", string("running"))]);
        busy.set("fixing", parsed(r#"{"what":"conflict","alone":true}"#));
        store.add(busy, true);
    }
    bench
        .folder
        .write("checks", r#"{"name":"unit","conclusion":"FAILURE"}"#);
    bench.looks();
    assert!(bench.notes(CHECKS).is_empty());
    store.change("one", |card| card.set("fixing", Value::Null));
    bench.looks();
    assert_eq!(
        bench.notes(CHECKS),
        ["Fixing the failing checks on its own, try 1 of 2"]
    );
    bench.board.stop();
}

#[test]
fn the_tries_start_over_when_the_same_trouble_comes_back_after_it_was_settled() {
    let mut card = Card::blank("c", vec![("worktree", string("/w"))]);
    let pull = |state: &str| {
        parsed(&format!(
            r#"{{"number":7,"state":"OPEN","mergeable":"{state}"}}"#
        ))
    };
    let note = || item("note", vec![("alone", string(CONFLICT))]);
    card.set("pull", pull("CONFLICTING"));
    noticed(&mut card);
    card.push(note());
    card.push(note());
    noticed(&mut card);
    assert_eq!((tries(&card, CONFLICT), tries(&card, CHECKS)), (2, 0));
    for state in ["MERGEABLE", "CONFLICTING"] {
        card.set("pull", pull(state));
        noticed(&mut card);
    }
    assert_eq!(tries(&card, CONFLICT), 0);
    assert_eq!(list(&card.0, "items").len(), 4);
}

#[test]
fn a_squad_that_says_nothing_goes_all_the_way_and_an_unknown_level_is_refused() {
    assert_eq!(level(""), Some(MERGES));
    assert_eq!(
        [MERGES, FIXES, OFF].map(level),
        [MERGES, FIXES, OFF].map(Some)
    );
    assert_eq!(level("always"), None);
    assert!(!passes(&parsed(r#"{"state":"OPEN","checks":""}"#)));
}

#[test]
fn a_task_goes_from_a_conflict_to_done_with_nobody_clicking() {
    let bench = bench("alone-whole", "", HIGH);
    bench.runs("", &["git", "clone", "--quiet", "--bare", "tree", "origin"]);
    let origin = bench.folder.0.join("origin").to_string_lossy().into_owned();
    bench.runs("tree", &["git", "remote", "add", "origin", &origin]);
    for (branch, words) in [("main", "theirs\n"), ("task", "ours\n")] {
        bench.runs("tree", &["git", "checkout", "--quiet", branch]);
        bench.folder.write("tree/a.ts", words);
        bench.runs("tree", &["git", "commit", "--quiet", "-am", branch]);
        bench.runs("tree", &["git", "push", "--quiet", "origin", branch]);
    }
    bench.folder.write("mergeable", "CONFLICTING");
    bench.folder.write("works", "");
    bench.board.flow.store.change(ID, |card| {
        card.say("planState", "accepted");
        card.set("tiers", parsed(r#"{"review":{"model":"b:one"}}"#));
        let mut trees = list(&card.0, "trees").to_vec();
        set(&mut trees[0], "base", string("origin/main"));
        card.set("trees", Value::Array(trees));
    });
    bench.looks();
    let start = Instant::now();
    while !bench.card().is("column", "done") {
        bench.looks();
        let card = bench.card().0.to_json();
        assert!(start.elapsed() < Duration::from_secs(20), "{card}");
        std::thread::sleep(Duration::from_millis(20));
    }
    bench.rests();
    assert_eq!(bench.notes(CONFLICT).len(), 1);
    assert_eq!(bench.merges(), 1);
    assert_eq!(bench.folder.read("reader.log").lines().count(), 1);
    let line = "C1 I1 R1 K2 = 5, autonomous";
    assert!(bench.notes(MERGES)[0].ends_with(line));
    let told = bench.folder.read("gh.log");
    assert!(told.contains(&format!("--match-head-commit {}", bench.head())));
    bench.runs(
        "tree",
        &["git", "merge-base", "--is-ancestor", "origin/main", "HEAD"],
    );
    bench.board.stop();
}

#[test]
fn a_review_begun_while_the_merge_is_checked_still_stops_it() {
    let bench = bench("alone-raced", MERGES, LOW);
    let flow = &bench.board.flow;
    flow.delivery.looked(flow, &bench.card());
    assert!(merges(&bench.card()));
    let slow = GH.replace(
        "\"repo view\")",
        "\"repo view\") touch \"$DIR/asked\"; sleep 1;",
    );
    bench.folder.write("bin/gh", &slow);
    flow.presses_on(ID);
    waited(|| bench.folder.0.join("asked").exists());
    let thread = r#"[{"id":"t","path":"a.ts","comments":[{"id":"c","text":"Why?"}]}]"#;
    flow.store
        .change(ID, |card| card.set("threads", parsed(thread)));
    bench.rests();
    assert_eq!(bench.merges(), 0);
    assert!(bench.notes(MERGES).is_empty());
    bench.board.stop();
}
