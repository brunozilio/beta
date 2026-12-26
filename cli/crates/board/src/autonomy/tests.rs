use super::{FIXES, MERGES, OFF, TRIES, level, merges, passes, tries};
use crate::begins::Work;
use crate::card::{Card, item, spoken};
use crate::hub;
use crate::lanes::tests::{crowded, emptied, on};
use crate::opinion::print;
use crate::owners::Owner;
use crate::projects::Project;
use crate::queue::Waiting;
use crate::routes::{Call, Refused};
use crate::testing::{Folk, Scratch, environment, parsed, repository};
use crate::trouble::{CHECKS, CONFLICT, noticed};
use crate::value::{list, object, set, string, text, within};
use crate::{Asked, Board, Opening, Person, syncing, tasks};
use access::Role;
use json::Value;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const ID: &str = "0000000c-0000-4000-8000-000000000000";
const GH: &str = r##"#!/bin/sh
echo "gh $*" >> "$DIR/gh.log"
said() { cat "$DIR/$1" 2>/dev/null || echo "$2"; }
hook() { [ ! -f "$DIR/on.$1" ] || . "$DIR/on.$1"; }
[ "$1 $2" != "pr view" ] || hook "view.$(grep -c '^gh pr view' "$DIR/gh.log")"
[ "$1 $2" != "repo view" ] || hook method
[ "$1 $2" != "pr merge" ] || echo "as ${GH_CONFIG_DIR:-server}" >> "$DIR/as.log"
case "$1 $2" in
  "repo view") echo '{"viewerDefaultMergeMethod":"'$(said "method.${PWD##*/}" "$(said method SQUASH)")'"}'; [ ! -f "$DIR/lost" ] ;;
  "pr view") [ -f "$DIR/down" ] && exit 1; echo '{"url":"https://g/'$(said moved)$3'","number":'$3',"state":"'$(said "state.$3" OPEN)'","baseRefName":"'$(said "base.$3" "$(said base main)")'","mergeable":"'$(said mergeable MERGEABLE)'","mergeStateStatus":"'$(said ready CLEAN)'","headRefOid":"'$(cat "$DIR/head.$3" 2>/dev/null || cat "$DIR/head" 2>/dev/null || git rev-parse HEAD)'","latestReviews":['$(said reviews)'],"statusCheckRollup":['$(said "checks.$3" "$(said checks '{"name":"unit","conclusion":"SUCCESS"}')")']}' ;;
  "api graphql")
    for about; do :; done
    said "opinions.${about##*/}" "$(said opinions '{"data":{"resource":{"latestOpinionatedReviews":{"pageInfo":{"hasNextPage":false},"nodes":[]}}}}')"
    [ ! -f "$DIR/mute" ] ;;
  "pr merge")
    [ -f "$DIR/refuse.$3" ] && { echo "not allowed to merge" >&2; exit 1; }
    [ -f "$DIR/refuse" ] && { . "$DIR/refuse"; echo "not allowed to merge" >&2; exit 1; }
    [ -f "$DIR/always" ] && { echo "HTTP 502" >&2; exit 1; }
    [ -f "$DIR/flaky" ] && { . "$DIR/flaky"; rm "$DIR/flaky"; echo "HTTP 502" >&2; exit 1; }
    [ -f "$DIR/queue" ] && { . "$DIR/queue"; exit 0; }
    echo MERGED > "$DIR/state.$3"; hook "merged.$3" ;;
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
    echo read | tee -a "$DIR/gh.log" >> "$DIR/reader.log"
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

const AUDIT: &str = "home/logs/audit.jsonl";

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

fn appended(path: &Path, line: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut options = fs::OpenOptions::new();
    let mut file = options.append(true).create(true).open(path).unwrap();
    writeln!(file, "{line}").unwrap();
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
    let (path, audit) = (folder.0.join("acts"), folder.0.join(AUDIT));
    let noted = move |person: &crate::Person, did: &str, fields: &[(&str, &str)]| {
        let mut line = vec![("id", string(&person.id)), ("did", string(did))];
        line.extend(fields.iter().map(|(name, value)| (*name, string(*value))));
        appended(&audit, &object(line).to_json());
        let fields: Vec<String> = fields.iter().map(|(n, v)| format!(" {n}={v}")).collect();
        appended(&path, &format!("{} {did}{}", person.id, fields.concat()));
    };
    Board::open(Opening {
        home: folder.0.join("home"),
        program: folder.0.join("bin/agent"),
        workspace: folder.0.clone(),
        environment,
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(Ids),
        noted: Arc::new(noted),
        people: Arc::new(Folk::with(&[("ana", Role::Admin), ("root", Role::Admin)])),
    })
    .unwrap()
}

fn fixed(what: &str, pull: &str) -> Value {
    super::noted(("pull", ""), what, &[pull.to_string()])
}

fn branched(tree: &Path, why: &str) -> String {
    repository(tree);
    let programs = crate::testing::programs();
    for line in [
        &["git", "checkout", "--quiet", "-b", "task"][..],
        &["git", "commit", "--quiet", "--allow-empty", "-m", why],
    ] {
        assert!(programs.run(line, tree).ok);
    }
    syncing::head(&programs, tree).trim().to_string()
}

fn bench(name: &str, autonomy: &str, risk: &str) -> Bench {
    let folder = Scratch::new(name);
    let board = opened(&folder);
    let tree = folder.0.join("tree");
    let head = branched(&tree, "more");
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

    fn paired(name: &str) -> Bench {
        let bench = bench(name, MERGES, LOW);
        bench.adds("web", 8);
        bench
    }

    fn adds(&self, name: &str, number: u8) {
        let tree = self.folder.0.join(name);
        let head = branched(&tree, name);
        let path = tree.to_string_lossy();
        let tree = parsed(&format!(
            r#"{{"name":"{name}","path":"{path}","repo":"{path}","branch":"task","base":"main","pull":{{"number":{number},"state":"OPEN","head":"{head}"}}}}"#
        ));
        self.board.flow.store.change(ID, |card| {
            let mut trees = list(&card.0, "trees").to_vec();
            trees.push(tree);
            card.set("trees", Value::Array(trees));
        });
        self.read();
    }

    fn read(&self) {
        let flow = &self.board.flow;
        let now = print(&tasks::changes(&flow.programs, &self.card()));
        flow.store.change(ID, |card| {
            for name in ["gate", "opinion"] {
                if let Some(held) = within(&mut card.0, name) {
                    set(held, "print", string(&now));
                }
            }
        });
    }

    fn acts(&self, did: &str) -> Vec<String> {
        let acts = self.folder.read("acts");
        let own = acts.lines().filter(|line| line.contains(did));
        own.map(str::to_string).collect()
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
        flow.looks_on(&self.card());
    }

    fn settles(&self) {
        self.rests();
        self.board.flow.store.change(ID, |card| {
            card.set("fixing", Value::Null);
            card.set("starting", Value::Null);
            card.set("lane", Value::Null);
            card.set("due", Value::Null);
            card.say("column", "review");
            card.say("state", "idle");
        });
    }

    fn follows_origin(&self, folder: &str, at: usize) {
        let file = format!("{folder}/a.ts");
        self.runs(folder, &["git", "checkout", "--quiet", "main"]);
        self.folder.write(&file, "taken back\n");
        self.runs(folder, &["git", "commit", "--quiet", "-am", "taken back"]);
        self.runs(folder, &["git", "checkout", "--quiet", "task"]);
        self.runs(folder, &["git", "merge", "--quiet", "-m", "main", "main"]);
        self.runs("", &["git", "clone", "--quiet", "--bare", folder, "origin"]);
        let origin = self.folder.0.join("origin").to_string_lossy().into_owned();
        self.runs(folder, &["git", "remote", "add", "origin", &origin]);
        self.runs(folder, &["git", "fetch", "--quiet", "origin"]);
        self.board.flow.store.change(ID, |card| {
            let mut trees = list(&card.0, "trees").to_vec();
            set(&mut trees[at], "base", string("origin/main"));
            card.set("trees", Value::Array(trees));
        });
        self.read();
    }

    fn logs_git(&self) {
        let git = "#!/bin/sh\necho \"$*\" >> \"$DIR/git.log\"\nPATH=${PATH#*:}\nexec git \"$@\"\n";
        self.git_is(git);
    }

    fn git_is(&self, script: &str) {
        self.folder.write("bin/git", script);
        let own = fs::Permissions::from_mode(0o755);
        fs::set_permissions(self.folder.0.join("bin/git"), own).unwrap();
    }

    fn changes_before_the_fix(&self, change: impl FnOnce()) {
        let git = r#"#!/bin/sh
PATH=${PATH#*:}
case "$*" in *"rev-parse HEAD")
  if mkdir "$DIR/chosen" 2>/dev/null; then
    for _ in $(seq 400); do [ -f "$DIR/go" ] && break; sleep 0.05; done
  fi ;;
esac
exec git "$@"
"#;
        self.git_is(git);
        std::thread::scope(|scope| {
            scope.spawn(|| self.board.flow.presses_on(ID));
            waited(|| self.folder.0.join("chosen").exists());
            change();
            self.folder.write("go", "");
        });
    }

    fn held<T: Send>(
        &self,
        hook: &str,
        starts: impl FnOnce() -> T + Send,
        change: impl FnOnce(),
    ) -> T {
        let waits = r#"if mkdir "$DIR/held" 2>/dev/null; then
  for _ in $(seq 400); do [ -f "$DIR/go" ] && break; sleep 0.05; done
fi"#;
        self.folder.write(hook, waits);
        std::thread::scope(|scope| {
            let started = scope.spawn(starts);
            waited(|| self.folder.0.join("held").exists());
            change();
            self.folder.write("go", "");
            started.join().unwrap()
        })
    }

    fn held_at_the_method(&self, change: impl FnOnce()) {
        self.held("on.method", || self.looks(), change);
    }

    fn clicks_merge(&self) -> u16 {
        let path = format!("/api/cards/{ID}/merge");
        let asked = Asked {
            method: "POST",
            path: &path,
            query: "",
            body: br#"{"method":"rebase"}"#,
        };
        let ana = Person {
            id: "ana".to_string(),
            name: "Ana".to_string(),
            role: Role::Admin,
            alone: false,
        };
        self.board.answer(&asked, &ana).status
    }

    fn merges(&self) -> usize {
        self.folder.read("gh.log").matches("gh pr merge").count()
    }

    fn notes(&self, what: &str) -> Vec<String> {
        let card = self.card();
        let items = card.items().iter();
        let own = items.filter(|item| text(item, super::ALONE) == what);
        own.map(|item| text(item, "text").to_string()).collect()
    }

    fn heard(&self, words: &str) -> bool {
        let log = fs::read_to_string(self.folder.0.join("agent.log"));
        log.is_ok_and(|log| log.contains(words))
    }

    fn hears(&self, words: &[&str]) {
        waited(|| words.iter().all(|each| self.heard(each)));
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
    let line = "C1 I1 R1 K1 = 4, autonomous";
    let said = format!("Pull request #7 merged without a review, the risk is low: {line}");
    assert_eq!(bench.notes(MERGES), [said]);
    let act = format!("server task merge task={ID} method=squash pull=https://g/7 risk={line}");
    assert_eq!(bench.acts("task merge"), [act]);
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
        |card| card.set("unheard", parsed(r#"{"text":"Rename it","images":[]}"#)),
        |card| {
            card.set(
                "starting",
                parsed(r#"{"text":"Rename it","lane":"working"}"#),
            )
        },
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
        ("base", "release", "main"),
        ("base", "", "main"),
        ("ready", "BLOCKED", "CLEAN"),
        ("mergeable", "UNKNOWN", "MERGEABLE"),
        (
            "reviews",
            r#"{"author":{"login":"bia"},"state":"CHANGES_REQUESTED"}"#,
            "",
        ),
        (
            "reviews",
            r#"{"author":null,"state":"CHANGES_REQUESTED"}"#,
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
    store.change(ID, |card| {
        card.set("threads", Value::Null);
        card.say("engineer", "fail:Edit:not found");
    });
    bench.looks();
    waited(|| bench.merges() == 1);
    bench.rests();
    bench.board.stop();
}

fn opinions(nodes: &str, more: bool) -> String {
    format!(
        r#"{{"data":{{"resource":{{"latestOpinionatedReviews":{{"pageInfo":{{"hasNextPage":{more}}},"nodes":[{nodes}]}}}}}}}}"#
    )
}

#[test]
fn a_comment_after_asking_for_changes_does_not_take_the_request_back() {
    let bench = bench("alone-commented", MERGES, LOW);
    let commented = r#"{"author":{"login":"bia"},"state":"COMMENTED"}"#;
    bench.folder.write("reviews", commented);
    let asked = opinions(r#"{"state":"CHANGES_REQUESTED"}"#, false);
    bench.folder.write("opinions", &asked);
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    assert!(bench.notes(MERGES).is_empty());
    assert!(bench.card().is("column", "review"));
    let log = bench.folder.read("gh.log");
    assert!(log.contains("latestOpinionatedReviews(first: 100)"));
    assert!(log.contains("--hostname g ") && log.contains("-f url=https://g/7"));
    let approved = opinions(r#"{"state":"APPROVED"},{"state":"DISMISSED"}"#, false);
    bench.folder.write("opinions", &approved);
    bench.looks();
    waited(|| bench.merges() == 1);
    bench.rests();
    bench.board.stop();
}

#[test]
fn an_answer_about_the_reviews_that_is_missing_or_cut_waits_for_a_person() {
    let bench = bench("alone-cut", MERGES, LOW);
    let approved = r#"{"state":"APPROVED"}"#;
    let whole = opinions(approved, false);
    for said in [
        String::new(),
        "{}".to_string(),
        r#"{"data":{"resource":null}}"#.to_string(),
        r#"{"data":{"resource":{"latestOpinionatedReviews":null}}}"#.to_string(),
        opinions(approved, true),
        opinions("null", false),
        opinions(r#"{"state":"ELSE"}"#, false),
        whole.replace(r#""pageInfo":{"hasNextPage":false},"#, ""),
        whole.replace(&format!("[{approved}]"), "null"),
        whole.replacen('{', r#"{"errors":[{"message":"timeout"}],"#, 1),
    ] {
        bench.folder.write("opinions", &said);
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), 0, "{said}");
    }
    bench.folder.write("opinions", &whole);
    bench.folder.write("mute", "");
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    assert!(bench.notes(MERGES).is_empty());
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
    bench.runs("tree", &["git", "commit", "--quiet", "-am", "unread"]);
    bench.folder.write("head", &bench.head());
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
    bench.follows_origin("tree", 0);
    bench.folder.write("mergeable", "CONFLICTING");
    let store = &bench.board.flow.store;
    for at in 1..=TRIES + 1 {
        bench.looks();
        bench.looks();
        let tried = at.min(TRIES);
        assert_eq!(bench.notes(CONFLICT).len(), tried);
        let fixing = bench.card().0.get("fixing").cloned().unwrap_or(Value::Null);
        assert_eq!(text(&fixing, "what") == CONFLICT, at <= TRIES);
        bench.settles();
    }
    let acts = bench.folder.read("acts");
    assert_eq!(acts.matches("server task fix").count(), TRIES, "{acts}");
    store.change(ID, |card| card.push(spoken("user", "Try again")));
    assert_eq!(tries(&bench.card(), CONFLICT), 0);
    assert_eq!(bench.merges(), 0);
    bench.board.stop();
}

#[test]
fn a_fix_whose_turn_could_not_begin_is_not_told_as_an_act() {
    let bench = bench("alone-unbegun", FIXES, HIGH);
    bench.folder.write("mergeable", "CONFLICTING");
    bench.looks();
    bench.rests();
    assert_eq!(bench.notes(CONFLICT).len(), 1);
    assert!(bench.card().is("state", "failed"));
    assert!(bench.acts("task fix").is_empty());
    bench.board.stop();
}

#[test]
fn a_fix_that_fails_before_its_turn_keeps_what_the_person_had_said() {
    let looks = |bench: &Bench| bench.looks();
    let clicks = |bench: &Bench| {
        let flow = &bench.board.flow;
        assert!(flow.delivery.looked(flow, &bench.card()));
        on(&bench.board, ID, "fix", r#"{"what":"conflict"}"#);
    };
    for (name, level, fixes) in [
        ("alone-unbegun-said", FIXES, looks as fn(&Bench)),
        ("alone-unbegun-click", OFF, clicks),
    ] {
        let bench = bench(name, level, HIGH);
        let store = &bench.board.flow.store;
        bench.folder.write("mergeable", "CONFLICTING");
        let before = r#"{"text":"Keep the label","images":["p.png"]}"#;
        store.change(ID, |card| card.set("unheard", parsed(before)));
        fixes(&bench);
        bench.rests();
        let card = bench.card();
        assert!(card.is("state", "failed"), "{name}");
        assert!(!crate::starting::starts(&card), "{name}");
        let kept = card.0.get("unheard").map(Value::to_json);
        assert_eq!(kept.as_deref(), Some(before), "{name}");
        let plain = parsed(r#"{"text":"Keep the label","images":[]}"#);
        store.change(ID, |card| card.set("unheard", plain));
        on(&bench.board, ID, "message", r#"{"text":"Rename it"}"#);
        bench.hears(&["Keep the label", "Rename it"]);
        bench.rests();
        let log = bench.folder.read("agent.log");
        let (_, now) = log.rsplit_once("The person now says:").unwrap();
        assert!(!now.contains("Resolve the conflict"), "{name} {log}");
        bench.board.stop();
    }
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
        ["Fixing the failing checks on its own, try 1 of 2, risk C1 I1 R2 K1 = 5, guided"]
    );
    let act = format!("server task fix task={ID} what=checks risk=C1 I1 R2 K1 = 5, guided");
    bench.rests();
    assert_eq!(bench.acts("task fix"), [act]);
    bench.settles();
    store.change(ID, |card| card.set("opinion", Value::Null));
    bench.looks();
    assert_eq!(
        bench.notes(CHECKS)[1],
        "Fixing the failing checks on its own, try 2 of 2"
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
    let note = || fixed(CONFLICT, " #7");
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
    let bare = parsed(r#"{"state":"OPEN","checks":"","base":"main"}"#);
    assert!(!passes(&bare, "main"));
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
    bench.held_at_the_method(|| {
        let thread = r#"[{"id":"t","path":"a.ts","comments":[{"id":"c","text":"Why?"}]}]"#;
        let store = &bench.board.flow.store;
        store.change(ID, |card| card.set("threads", parsed(thread)));
    });
    bench.rests();
    assert_eq!(bench.merges(), 0);
    assert!(bench.notes(MERGES).is_empty());
    bench.board.stop();
}

#[test]
fn a_lender_who_loses_access_while_the_merge_is_checked_signs_nothing() {
    let bench = bench("alone-unlent", MERGES, LOW);
    let failed = "0000000e-0000-4000-8000-000000000000";
    let owner = parsed(r#"{"id":"ana","name":"Ana","role":"admin"}"#);
    let store = &bench.board.flow.store;
    store.add(Card::blank(failed, vec![("owner", owner)]), true);
    store.change(ID, |card| {
        card.say("engineer", "fail:Edit:not found");
        card.say("lender", failed);
    });
    let ana = Owner::with("ana", Role::Admin);
    let own = hub::folder(&bench.folder.0.join("home"), &ana);
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("who.json"), r#"{"login":"ana","id":1}"#).unwrap();
    let people = &bench.board.flow.people;
    bench.held_at_the_method(|| people.admit("ana", false).unwrap());
    bench.rests();
    assert_eq!(bench.merges(), 0);
    bench.looks();
    bench.rests();
    assert_eq!(bench.folder.read("as.log"), "as server\n");
    bench.board.stop();
}

#[test]
fn a_message_sent_while_the_merge_is_checked_goes_to_the_agent_and_nothing_is_merged() {
    let bench = bench("alone-spoken", MERGES, LOW);
    bench.held_at_the_method(|| {
        let said = Waiting::of("Rename the label first", "", &crate::Person::server());
        bench.board.flow.heard(ID, said);
        assert!(bench.card().is("state", "idle") && crate::lanes::queued(&bench.card()));
    });
    waited(|| {
        let log = bench.folder.0.join("agent.log");
        fs::read_to_string(log).is_ok_and(|log| log.contains("Rename the label first"))
    });
    assert_eq!(bench.merges(), 0);
    assert!(bench.notes(MERGES).is_empty());
    bench.board.stop();
}

#[test]
fn a_merge_github_fails_for_a_moment_is_tried_again_only_while_everything_still_holds() {
    let refused =
        r#"echo '{"author":{"login":"bia"},"state":"CHANGES_REQUESTED"}' > "$DIR/reviews""#;
    let asked = opinions(r#"{"state":"CHANGES_REQUESTED"}"#, false);
    let hidden = format!(r#"echo '{asked}' > "$DIR/opinions""#);
    for (name, then, tries) in [
        ("alone-flaky", "", 2),
        ("alone-flaky-hidden", hidden.as_str(), 1),
        ("alone-flaky-refused", refused, 1),
        ("alone-flaky-unchecked", r#"echo > "$DIR/checks""#, 1),
        ("alone-flaky-moved", r#"echo release > "$DIR/base""#, 1),
        ("alone-flaky-unseen", r#"touch "$DIR/down""#, 1),
    ] {
        let bench = bench(name, MERGES, LOW);
        bench.folder.write("flaky", then);
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), tries, "{name}");
        let notes = bench.notes(MERGES);
        assert_eq!(notes.len(), 1, "{name}");
        assert_eq!(notes[0].contains("HTTP 502"), tries == 1, "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_merge_github_failed_and_then_did_not_answer_is_not_begun_again_at_each_look() {
    let bench = bench("alone-flaky-again", MERGES, LOW);
    for _ in 0..3 {
        bench.folder.write("flaky", r#"touch "$DIR/down""#);
        bench.looks();
        bench.rests();
        let _ = fs::remove_file(bench.folder.0.join("down"));
    }
    assert_eq!(bench.merges(), 1);
    assert_eq!(bench.notes(MERGES).len(), 1);
    bench.board.stop();
}

#[test]
fn nothing_is_merged_while_one_of_the_pull_requests_has_a_request_hidden_by_a_comment() {
    let bench = Bench::paired("alone-pair-hidden");
    let asked = opinions(r#"{"state":"CHANGES_REQUESTED"}"#, false);
    bench.folder.write("opinions.8", &asked);
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    bench.folder.write("opinions.8", &opinions("", false));
    bench.looks();
    waited(|| bench.card().is("column", "done"));
    bench.rests();
    assert_eq!(bench.merges(), 2);
    bench.board.stop();
}

#[test]
fn each_pull_request_merged_is_told_with_its_own_method_even_when_the_next_one_fails() {
    for (name, refused) in [("alone-pair", false), ("alone-pair-refused", true)] {
        let bench = Bench::paired(name);
        bench.folder.write("method.web", "REBASE");
        if refused {
            bench.folder.write("refuse.8", "");
        }
        for _ in 0..3 {
            bench.looks();
            bench.rests();
        }
        assert_eq!(bench.merges(), 2, "{name}");
        let acts = bench.acts("task merge");
        assert!(acts[0].contains("method=squash pull=https://g/7"), "{name}");
        assert_eq!(acts.len(), if refused { 1 } else { 2 }, "{name}");
        let notes = bench.notes(MERGES);
        assert_eq!(notes.len(), 2, "{name}");
        assert!(notes[0].starts_with("Pull request #7 merged"), "{name}");
        if refused {
            assert!(notes[1].contains("not allowed to merge"), "{name}");
        } else {
            assert!(acts[1].contains("method=rebase pull=https://g/8"));
            assert!(notes[1].starts_with("Pull request #8 merged"));
        }
        bench.board.stop();
    }
}

#[test]
fn a_failed_merge_holds_only_the_pull_request_that_was_tried() {
    let bench = Bench::paired("alone-pair-fixed");
    bench.folder.write("refuse.7", "");
    for _ in 0..2 {
        bench.looks();
        bench.rests();
    }
    assert_eq!((bench.merges(), bench.notes(MERGES).len()), (1, 1));
    fs::remove_file(bench.folder.0.join("refuse.7")).unwrap();
    bench.runs(
        "tree",
        &["git", "commit", "--quiet", "--allow-empty", "-m", "fixed"],
    );
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 3);
    assert!(bench.card().is("column", "done"));
    bench.board.stop();
}

#[test]
fn a_change_left_in_a_repository_with_nothing_to_merge_it_waits_for_a_person() {
    let commits = ["git", "commit", "--quiet", "-am", "left"];
    for (name, state, sent) in [
        ("alone-left-commit", "", true),
        ("alone-left-loose", "", false),
        ("alone-left-merged", "MERGED", true),
    ] {
        let bench = Bench::paired(name);
        let store = &bench.board.flow.store;
        if state.is_empty() {
            bench.runs("web", &["git", "reset", "--quiet", "--hard", "main"]);
        }
        store.change(ID, |card| {
            let mut trees = list(&card.0, "trees").to_vec();
            match (state, within(&mut trees[1], "pull")) {
                ("", _) => set(&mut trees[1], "pull", Value::Null),
                (state, Some(pull)) => set(pull, "state", string(state)),
                _ => {}
            }
            card.set("trees", Value::Array(trees));
        });
        bench.folder.write("state.8", "MERGED");
        let web = bench.folder.0.join("web");
        let merged = syncing::head(&crate::testing::programs(), &web);
        bench.folder.write("head.8", merged.trim());
        let before = bench.folder.read("web/a.ts");
        bench.folder.write("web/a.ts", "left behind\n");
        if sent {
            bench.runs("web", &commits);
        }
        bench.read();
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), 0, "{name}");
        assert!(bench.notes(MERGES).is_empty(), "{name}");
        match sent {
            true => bench.runs("web", &["git", "reset", "--quiet", "--hard", "HEAD~1"]),
            false => bench.folder.write("web/a.ts", &before),
        }
        bench.read();
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), 1, "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_commit_sent_while_github_is_asked_is_not_merged_before_it_is_read() {
    let bench = bench("alone-late-commit", MERGES, LOW);
    let late = r#"echo unread > a.ts; git commit --quiet -am unread"#;
    bench.folder.write("on.view.2", late);
    bench.board.flow.store.change(ID, |card| {
        card.say("planState", "accepted");
        card.set("tiers", parsed(r#"{"review":{"model":"b:one"}}"#));
    });
    let before = bench.head();
    waited(|| {
        bench.looks();
        bench.merges() == 1
    });
    bench.rests();
    let (log, late) = (bench.folder.read("gh.log"), bench.head());
    assert_ne!(late, before);
    let at = |line: &str| log.lines().position(|each| each.starts_with(line));
    let merged = at(&format!(
        "gh pr merge 7 --squash --match-head-commit {late}"
    ));
    assert!(at("read").is_some() && at("read") < merged, "{log}");
    bench.board.stop();
}

#[test]
fn a_commit_taken_back_while_the_changes_are_compared_is_not_merged_unread() {
    let bench = bench("alone-taken-back", MERGES, LOW);
    let read = bench.head();
    bench.folder.write("tree/a.ts", "unread\n");
    bench.runs("tree", &["git", "commit", "--quiet", "-am", "unread"]);
    bench.folder.write("head", &bench.head());
    let flow = &bench.board.flow;
    assert!(flow.delivery.looked(flow, &bench.card()));
    bench.folder.write("on.method", r#"touch "$DIR/landing""#);
    let git = r#"#!/bin/sh
PATH=${PATH#*:}
case "$*" in *" -U3 "*)
  [ -f "$DIR/landing" ] && rm "$DIR/landing" && git reset --quiet --hard READ ;;
esac
exec git "$@"
"#;
    bench.git_is(&git.replace("READ", &read));
    flow.presses_on(ID);
    waited(|| bench.head() == read);
    bench.rests();
    assert_eq!(bench.merges(), 0);
    bench.board.stop();
}

#[test]
fn changes_that_were_not_sent_are_neither_compared_nor_read_again() {
    let bench = bench("alone-unsent", MERGES, LOW);
    bench.board.flow.store.change(ID, |card| {
        card.say("planState", "accepted");
        card.set("tiers", parsed(r#"{"review":{"model":"b:one"}}"#));
    });
    bench.folder.write("head", &bench.head());
    bench.folder.write("tree/a.ts", "unsent\n");
    bench.runs("tree", &["git", "commit", "--quiet", "-am", "unsent"]);
    let flow = &bench.board.flow;
    assert!(flow.delivery.looked(flow, &bench.card()));
    bench.logs_git();
    flow.presses_on(ID);
    bench.rests();
    let asked = bench.folder.read("git.log");
    assert!(asked.contains("rev-parse HEAD"), "{asked}");
    assert!(!asked.contains(" -U3 "), "{asked}");
    assert!(!bench.folder.0.join("reader.log").exists());
    assert_eq!(bench.merges(), 0);
    bench.board.stop();
}

#[test]
fn nothing_goes_in_when_another_pull_request_is_held_just_before_the_first_merge_or_its_retry() {
    let asked = opinions(r#"{"state":"CHANGES_REQUESTED"}"#, false);
    let holds = format!(r#"echo '{asked}' > "$DIR/opinions.8""#);
    for (name, moment, tries) in [
        ("alone-pair-late", "on.method", 0),
        ("alone-pair-retry", "flaky", 1),
    ] {
        let bench = Bench::paired(name);
        bench.folder.write(moment, &holds);
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), tries, "{name}");
        assert!(bench.acts("task merge").is_empty(), "{name}");
        bench.board.stop();
    }
}

#[test]
fn after_the_first_merge_the_next_waits_while_any_of_the_others_is_held() {
    let asked = opinions(r#"{"state":"CHANGES_REQUESTED"}"#, false);
    let holds = format!(r#"echo '{asked}' > "$DIR/opinions.9""#);
    let fails = r#"cp "$DIR/later" "$DIR/flaky""#;
    for (name, then, tries) in [
        ("alone-three", holds.as_str(), 1),
        ("alone-three-retry", fails, 2),
    ] {
        let bench = Bench::paired(name);
        bench.adds("app", 9);
        bench.folder.write("later", &holds);
        bench.folder.write("on.merged.7", then);
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), tries, "{name}");
        assert_eq!(bench.acts("task merge").len(), 1, "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_change_in_the_folder_the_reading_leaves_out_waits_for_a_person() {
    let bench = bench("alone-unread-folder", MERGES, LOW);
    let read = bench.card();
    bench.folder.write("tree/.agents/skills/ship.md", "Ship\n");
    bench.runs("tree", &["git", "add", "--force", ".agents"]);
    bench.runs("tree", &["git", "commit", "--quiet", "-m", "skill"]);
    bench.read();
    assert_eq!(read.0.get("gate"), bench.card().0.get("gate"));
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    bench.runs("tree", &["git", "rm", "--quiet", "-r", ".agents"]);
    bench.runs("tree", &["git", "commit", "--quiet", "-m", "gone"]);
    bench.folder.write("tree/.agents/notes.md", "never sent\n");
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 1);
    bench.board.stop();
}

#[test]
fn each_pull_request_is_asked_about_only_once_before_the_first_merge() {
    let bench = Bench::paired("alone-asked-once");
    let flow = &bench.board.flow;
    assert!(flow.delivery.looked(flow, &bench.card()));
    bench.folder.write("gh.log", "");
    flow.presses_on(ID);
    bench.rests();
    let log = bench.folder.read("gh.log");
    let before = log.split("gh pr merge").next().unwrap();
    assert_eq!(before.matches("gh pr view").count(), 2, "{log}");
    assert_eq!(bench.merges(), 2);
    bench.board.stop();
}

#[test]
fn a_repository_whose_changes_git_cannot_tell_is_not_merged_with_the_others() {
    let bench = Bench::paired("alone-broken-diff");
    bench.folder.write("web/a.ts", "changed\n");
    bench.runs("web", &["git", "commit", "--quiet", "-am", "changed"]);
    let web = bench.folder.0.join("web");
    let asked = ["git", "rev-parse", "main:a.ts"];
    let blob = crate::testing::programs().run(&asked, &web).out;
    let (folder, name) = blob.trim().split_at(2);
    let blob = web.join(".git/objects").join(folder).join(name);
    let kept = fs::read(&blob).unwrap();
    fs::remove_file(&blob).unwrap();
    bench.read();
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    fs::write(&blob, kept).unwrap();
    bench.read();
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 2);
    bench.board.stop();
}

#[test]
fn a_pull_request_that_changes_its_address_is_still_the_one_that_was_read() {
    let bench = bench("alone-renamed", MERGES, LOW);
    let head = "b".repeat(40);
    let moves = format!(r#"echo new/ > "$DIR/moved"; echo {head} > "$DIR/head""#);
    bench.folder.write("on.view.2", &moves);
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    fs::remove_file(bench.folder.0.join("head")).unwrap();
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 1);
    bench.board.stop();
}

#[test]
fn a_new_try_asks_about_each_pull_request_left_only_once() {
    for (name, first, views) in [
        ("alone-once", true, ["78", "78"]),
        ("alone-once-next", false, ["78", "8"]),
    ] {
        let bench = Bench::paired(name);
        match first {
            true => bench.folder.write("flaky", ""),
            false => {
                bench.folder.write("later", "");
                let fails = r#"cp "$DIR/later" "$DIR/flaky""#;
                bench.folder.write("on.merged.7", fails);
            }
        }
        bench.looks();
        bench.rests();
        let log = bench.folder.read("gh.log");
        let between: Vec<&str> = log.split("gh pr merge").collect();
        let asked = |part: &&str| {
            let each = part.split("gh pr view ").skip(1);
            let mut numbers: Vec<&str> = each.map(|line| &line[..1]).collect();
            numbers.sort_unstable();
            numbers.concat()
        };
        let asked: Vec<String> = between[1..3].iter().map(asked).collect();
        assert_eq!(bench.merges(), 3, "{name}");
        assert_eq!(asked, views, "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_merge_github_did_not_confirm_is_not_told_as_the_server_s() {
    let landed = r#"echo MERGED > "$DIR/state.7""#;
    let other = format!(r#"{landed}; echo {} > "$DIR/head""#, "b".repeat(40));
    let release = format!(r#"{landed}; echo release > "$DIR/base""#);
    let found = "Pull request #7 is already merged; the server's own try was not confirmed";
    for (name, fails, then, told) in [
        ("alone-landed", "flaky", landed, &[found][..]),
        ("alone-landed-refused", "refuse", landed, &[found]),
        ("alone-landed-other", "flaky", other.as_str(), &[]),
        ("alone-landed-release", "flaky", release.as_str(), &[]),
    ] {
        let bench = bench(name, MERGES, LOW);
        bench.folder.write(fails, then);
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), 1, "{name}");
        assert!(bench.acts("task merge").is_empty(), "{name}");
        assert_eq!(bench.notes(MERGES), told, "{name}");
        bench.looks();
        bench.rests();
        assert!(bench.card().is("column", "done"), "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_pull_request_sent_to_another_base_gets_no_fix_against_the_old_one() {
    let bench = bench("alone-other-base", FIXES, HIGH);
    bench.folder.write("mergeable", "CONFLICTING");
    bench.folder.write("base", "release");
    bench.looks();
    assert!(bench.notes(CONFLICT).is_empty());
    let flow = &bench.board.flow;
    bench.folder.write("base", "main");
    assert!(flow.delivery.looked(flow, &bench.card()));
    bench.changes_before_the_fix(|| {
        bench.folder.write("base", "release");
        assert!(flow.delivery.looked(flow, &bench.card()));
    });
    assert!(bench.notes(CONFLICT).is_empty());
    bench.folder.write("base", "main");
    bench.looks();
    assert_eq!(bench.notes(CONFLICT).len(), 1);
    bench.board.stop();
}

#[test]
fn a_click_that_comes_after_the_server_began_the_fix_starts_no_other() {
    let bench = bench("alone-clicked-late", FIXES, HIGH);
    bench.folder.write("mergeable", "CONFLICTING");
    let flow = &bench.board.flow;
    assert!(flow.delivery.looked(flow, &bench.card()));
    let begun = parsed(r#"{"what":"conflict","at":1,"alone":true}"#);
    let kept = begun.clone();
    flow.store.change(ID, |card| card.set("fixing", kept));
    let person = Person::server();
    let call = Call {
        route: "POST /api/cards/:id/fix",
        id: ID,
        query: "",
        body: parsed(r#"{"what":"conflict"}"#),
        person: &person,
    };
    let refused = bench.board.fix_call(&call).err();
    assert_eq!(refused.map(|Refused(status, _)| status), Some(409));
    assert_eq!(bench.card().0.get("fixing"), Some(&begun));
    assert!(bench.card().is("state", "idle"));
    bench.board.stop();
}

#[test]
fn a_person_merging_by_hand_keeps_the_server_out_of_the_same_pull_request() {
    let bench = bench("alone-by-hand", MERGES, LOW);
    let flow = &bench.board.flow;
    assert!(flow.delivery.looked(flow, &bench.card()));
    let clicked = bench.held(
        "on.view.2",
        || bench.clicks_merge(),
        || {
            flow.presses_on(ID);
            assert!(!flow.errands.on(ID));
            assert_eq!(bench.clicks_merge(), 409);
        },
    );
    assert_eq!(clicked, 200);
    waited(|| bench.card().is("column", "done"));
    bench.rests();
    assert_eq!(bench.merges(), 1);
    assert!(
        bench
            .folder
            .read("gh.log")
            .contains("gh pr merge 7 --rebase")
    );
    assert!(bench.notes(MERGES).is_empty());
    bench.board.stop();
}

#[test]
fn a_base_rewritten_on_github_is_fetched_and_what_it_left_is_read_first() {
    let bench = bench("alone-rewritten", MERGES, LOW);
    bench.follows_origin("tree", 0);
    let origin = bench.folder.0.join("origin");
    let flow = &bench.board.flow;
    let read = bench.card().0.get("gate").cloned();
    let moves = |to: &str| {
        let line = ["git", "update-ref", "refs/heads/main", to];
        bench.runs("origin", &line);
    };
    moves("main~1");
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    assert_ne!(bench.card().0.get("gate").cloned(), read);
    assert!(tasks::changes(&flow.programs, &bench.card()).contains("+taken back"));
    bench.read();
    fs::rename(&origin, bench.folder.0.join("away")).unwrap();
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    fs::rename(bench.folder.0.join("away"), &origin).unwrap();
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 1);
    bench.board.stop();
}

#[test]
fn a_base_rewritten_after_the_first_merge_stops_the_next_one() {
    let rewrites = r#"git -C "$DIR/origin" update-ref refs/heads/main main~1"#;
    for (name, then, tries) in [
        ("alone-pair-based", "", 2),
        ("alone-pair-rewritten", rewrites, 1),
        ("alone-pair-unreached", r#"mv "$DIR/origin" "$DIR/away""#, 1),
    ] {
        let bench = Bench::paired(name);
        bench.follows_origin("web", 1);
        bench.folder.write("on.merged.7", then);
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), tries, "{name}");
        assert_eq!(bench.acts("task merge").len(), tries, "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_merge_github_took_and_made_of_another_commit_or_base_is_not_the_server_s() {
    let landed = r#"echo MERGED > "$DIR/state.7""#;
    let other = format!(r#"{landed}; echo {} > "$DIR/head.7""#, "b".repeat(40));
    let release = format!(r#"{landed}; echo release > "$DIR/base.7""#);
    for (name, then) in [
        ("alone-taken-other", other),
        ("alone-taken-release", release),
    ] {
        let bench = Bench::paired(name);
        bench.folder.write("queue", &then);
        for _ in 0..2 {
            bench.looks();
            bench.rests();
        }
        assert_eq!(bench.merges(), 1, "{name}");
        assert!(bench.acts("task merge").is_empty(), "{name}");
        assert!(bench.notes(MERGES).is_empty(), "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_pull_request_github_only_queued_holds_the_others_and_is_told_once_it_is_in() {
    let bench = Bench::paired("alone-queued");
    bench.folder.write("queue", "");
    for _ in 0..2 {
        bench.looks();
        bench.rests();
    }
    assert_eq!(bench.merges(), 1);
    assert!(bench.acts("task merge").is_empty());
    let told = "GitHub took pull request #7 to merge, but did not confirm it yet";
    assert_eq!(bench.notes(MERGES), [told]);
    assert!(bench.card().is("column", "review"));
    fs::remove_file(bench.folder.0.join("queue")).unwrap();
    bench.folder.write("state.7", "MERGED");
    for _ in 0..2 {
        bench.looks();
        bench.rests();
    }
    assert_eq!(bench.merges(), 2);
    let line = "C1 I1 R1 K1 = 4, autonomous";
    let act = |number: u8| {
        format!("server task merge task={ID} method=squash pull=https://g/{number} risk={line}")
    };
    assert_eq!(bench.acts("task merge"), [act(7), act(8)]);
    let merged = format!("Pull request #7 merged without a review, the risk is low: {line}");
    assert_eq!(bench.notes(MERGES)[1], merged);
    bench.board.stop();
}

#[test]
fn a_queued_merge_that_went_in_another_way_is_not_told_as_the_server_s() {
    for (name, by_hand) in [("alone-queued-other", false), ("alone-queued-hand", true)] {
        let bench = bench(name, MERGES, LOW);
        bench.folder.write("queue", "");
        bench.looks();
        bench.rests();
        assert_eq!(bench.notes(MERGES).len(), 1, "{name}");
        fs::remove_file(bench.folder.0.join("queue")).unwrap();
        if by_hand {
            assert_eq!(bench.clicks_merge(), 200);
        } else {
            bench.folder.write("head", &"b".repeat(40));
            bench.folder.write("state.7", "MERGED");
        }
        bench.looks();
        waited(|| bench.card().is("column", "done"));
        bench.rests();
        assert!(bench.acts("server task merge").is_empty(), "{name}");
        assert_eq!(bench.notes(MERGES).len(), 1, "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_merge_cut_by_a_restart_is_looked_at_again_and_opens_no_pull_request() {
    for (name, hook) in [
        ("alone-cut-server", "on.method"),
        ("alone-cut-person", "on.view.2"),
    ] {
        let bench = Bench::paired(name);
        let flow = &bench.board.flow;
        flow.store.change(ID, |card| {
            let mut trees = list(&card.0, "trees").to_vec();
            set(&mut trees[1], "pull", Value::Null);
            card.set("trees", Value::Array(trees));
        });
        assert!(flow.delivery.looked(flow, &bench.card()));
        let mut due = Value::Null;
        let starts = || match hook {
            "on.method" => flow.presses_on(ID),
            _ => assert_eq!(bench.clicks_merge(), 409),
        };
        bench.held(hook, starts, || {
            due = bench.card().0.get("due").cloned().unwrap();
            let failing = r#"{"name":"unit","conclusion":"FAILURE"}"#;
            bench.folder.write("checks", failing);
        });
        bench.rests();
        assert!(due != Value::Null && bench.merges() == 0, "{name}");
        bench.folder.write("web/a.ts", "never sent\n");
        flow.store.change(ID, |card| card.set("due", due));
        let looks = || bench.folder.read("gh.log").matches("gh pr view").count();
        let (before, count) = (looks(), bench.card().items().len());
        bench.logs_git();
        flow.recover();
        bench.rests();
        let card = bench.card();
        assert!(card.0.get("due").is_none_or(|due| *due == Value::Null));
        let log = bench.folder.read("git.log");
        assert!(!log.contains("commit") && !log.contains("push"), "{log}");
        assert!(!bench.folder.read("gh.log").contains("pr create"), "{name}");
        let told: Vec<&Value> = card.items().iter().skip(count).collect();
        assert!(
            told.iter().all(|item| text(item, "about") != "fail"),
            "{told:?}"
        );
        assert!(looks() > before, "{name}");
        bench.board.stop();
    }
}

#[test]
fn work_left_on_the_server_after_the_first_merge_stops_the_next_one() {
    let loose = r#"echo more > "$DIR/web/a.ts""#;
    let commit = format!(r#"{loose}; git -C "$DIR/web" commit --quiet -am more"#);
    let first = r#"echo more > "$DIR/tree/a.ts""#;
    for (name, then) in [
        ("alone-pair-loose", loose),
        ("alone-pair-commit", commit.as_str()),
        ("alone-pair-first", first),
    ] {
        let bench = Bench::paired(name);
        bench.folder.write("on.merged.7", then);
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), 1, "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_fix_that_waited_its_turn_begins_only_while_it_is_allowed_and_needed() {
    let failing = r#"{"name":"unit","conclusion":"FAILURE"}"#;
    let passing = r#"{"name":"unit","conclusion":"SUCCESS"}"#;
    for (name, file, said, begins) in [
        ("alone-line-kept", "checks", failing, true),
        ("alone-line-off", "", "", false),
        ("alone-line-gone", "checks", passing, false),
        ("alone-line-conflict", "mergeable", "CONFLICTING", false),
        ("alone-line-base", "base", "release", false),
        ("alone-line-moved", "head", "0b5e55ed", false),
    ] {
        let bench = bench(name, FIXES, HIGH);
        let flow = &bench.board.flow;
        let holder = crowded(&bench.board);
        bench.folder.write("checks", failing);
        let before = parsed(r#"{"text":"Keep the label","images":[]}"#);
        flow.store.change(ID, |card| card.set("unheard", before));
        bench.looks();
        assert!(crate::lanes::queued(&bench.card()), "{name}");
        assert_eq!(bench.notes(CHECKS).len(), 1, "{name}");
        if file.is_empty() {
            let squad = r#"{"id":"shop","name":"Shop","folders":[],"autonomy":"off"}"#;
            flow.projects.put(Project(parsed(squad))).unwrap();
        } else {
            bench.folder.write(file, said);
            assert!(flow.delivery.looked(flow, &bench.card()));
        }
        emptied(&bench.board, &holder);
        let card = bench.card();
        let fixing = card
            .0
            .get("fixing")
            .is_some_and(|held| *held != Value::Null);
        assert!(!crate::lanes::queued(&card), "{name}");
        assert_eq!(fixing, begins, "{name}");
        if begins {
            bench.hears(&["Keep the label", "pull request fail. The names"]);
            waited(|| bench.acts("task fix").len() == 1);
        } else {
            assert!(!flow.errands.on(ID), "{name}");
            assert!(
                card.is("column", "review") && card.is("state", "idle"),
                "{name}"
            );
            assert_eq!(tries(&card, CHECKS), 0, "{name}");
            let unheard = card.0.get("unheard").map(|held| text(held, "text"));
            assert_eq!(unheard, Some("Keep the label"), "{name}");
            let last = card.items().last().unwrap();
            assert!(
                text(last, "text").starts_with("The fix left the queue"),
                "{name}"
            );
        }
        bench.board.stop();
    }
}

#[test]
fn a_fix_that_waited_does_not_begin_over_a_commit_nobody_sent() {
    let bench = bench("alone-line-local", FIXES, HIGH);
    let holder = crowded(&bench.board);
    bench
        .folder
        .write("checks", r#"{"name":"unit","conclusion":"FAILURE"}"#);
    let store = &bench.board.flow.store;
    let before = parsed(r#"{"text":"Keep the label","images":[]}"#);
    store.change(ID, |card| card.set("unheard", before));
    bench.looks();
    assert!(crate::lanes::queued(&bench.card()));
    let line = ["git", "commit", "--quiet", "--allow-empty", "-m", "late"];
    bench.runs("tree", &line);
    emptied(&bench.board, &holder);
    bench.rests();
    let card = bench.card();
    assert!(!crate::lanes::queued(&card) && !crate::fixing::alone(&card));
    assert!(!crate::starting::starts(&card) && crate::starting::unheard(&card));
    assert!(card.is("column", "review") && card.is("state", "idle"));
    assert_eq!(tries(&card, CHECKS), 0);
    assert!(!bench.heard("pull request fail."));
    bench.looks();
    bench.hears(&["Keep the label", "pull request fail. The names"]);
    assert_eq!(bench.notes(CHECKS).len(), 2);
    bench.board.stop();
}

#[test]
fn a_fix_asks_github_once_more_before_its_turn_begins() {
    let passing = r#"{"name":"unit","conclusion":"SUCCESS"}"#;
    let changed = "The fix left the queue";
    for (name, file, said, why) in [
        ("alone-late-gone", "checks", passing, changed),
        ("alone-late-moved", "head", "0b5e55ed", changed),
        ("alone-late-merged", "state.7", "MERGED", changed),
        ("alone-late-down", "down", "", "The fix did not begin"),
    ] {
        let bench = bench(name, FIXES, HIGH);
        let holder = crowded(&bench.board);
        bench
            .folder
            .write("checks", r#"{"name":"unit","conclusion":"FAILURE"}"#);
        bench.looks();
        assert!(crate::lanes::queued(&bench.card()), "{name}");
        bench.folder.write(file, said);
        emptied(&bench.board, &holder);
        bench.rests();
        let card = bench.card();
        assert!(!crate::fixing::alone(&card), "{name}");
        assert!(!crate::starting::starts(&card), "{name}");
        assert!(card.is("column", "review"), "{name}");
        assert!(card.is("state", "idle"), "{name}");
        assert_eq!(tries(&card, CHECKS), 0, "{name}");
        let told = |item: &Value| text(item, "text").starts_with(why);
        assert!(card.items().iter().any(told), "{name}");
        assert!(!bench.heard("pull request fail."), "{name}");
        assert!(bench.acts("task fix").is_empty(), "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_fix_stopped_while_github_is_asked_does_not_begin() {
    let halts = |bench: &Bench| bench.board.flow.runner.halt(ID);
    let clicks = |bench: &Bench| {
        on(&bench.board, ID, "stop", "{}");
    };
    for (name, stops) in [
        ("alone-late-halted", halts as fn(&Bench)),
        ("alone-late-stopped", clicks),
    ] {
        let bench = bench(name, FIXES, HIGH);
        bench
            .folder
            .write("checks", r#"{"name":"unit","conclusion":"FAILURE"}"#);
        bench.held("on.view.2", || bench.looks(), || stops(&bench));
        bench.rests();
        let card = bench.card();
        assert!(!crate::fixing::alone(&card), "{name}");
        assert!(!crate::starting::starts(&card), "{name}");
        assert!(card.is("state", "idle"), "{name}");
        assert!(card.is("column", "review"), "{name}");
        assert!(!bench.heard("pull request fail."), "{name}");
        assert!(bench.acts("task fix").is_empty(), "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_fix_a_person_stopped_with_the_button_gives_its_try_back_and_stays_stopped() {
    let bench = bench("alone-late-button", FIXES, HIGH);
    bench
        .folder
        .write("checks", r#"{"name":"unit","conclusion":"FAILURE"}"#);
    let stops = || {
        on(&bench.board, ID, "stop", "{}");
    };
    bench.held("on.view.2", || bench.looks(), stops);
    bench.rests();
    let card = bench.card();
    assert_eq!(tries(&card, CHECKS), 0);
    let last = card.items().last().unwrap();
    assert_eq!(
        text(last, "text"),
        "The fix did not begin: a person stopped it"
    );
    bench.looks();
    bench.rests();
    assert_eq!(bench.notes(CHECKS).len(), 1);
    assert!(!bench.heard("pull request fail."));
    bench.board.stop();
}

#[test]
fn a_message_takes_the_place_of_a_fix_of_its_own_that_has_not_begun() {
    for (name, queued) in [("alone-said-queued", true), ("alone-said-asked", false)] {
        let bench = bench(name, FIXES, HIGH);
        let store = &bench.board.flow.store;
        bench
            .folder
            .write("checks", r#"{"name":"unit","conclusion":"FAILURE"}"#);
        let before = parsed(r#"{"text":"Keep the label","images":[]}"#);
        store.change(ID, |card| card.set("unheard", before));
        let writes = || {
            on(&bench.board, ID, "message", r#"{"text":"Rename it"}"#);
        };
        if queued {
            let holder = crowded(&bench.board);
            bench.looks();
            assert!(crate::lanes::queued(&bench.card()), "{name}");
            writes();
            assert!(crate::lanes::queued(&bench.card()), "{name}");
            emptied(&bench.board, &holder);
        } else {
            bench.held("on.view.2", || bench.looks(), writes);
        }
        bench.hears(&["Keep the label", "Rename it"]);
        bench.rests();
        let card = bench.card();
        assert!(!crate::fixing::alone(&card), "{name}");
        let mut items = card.items().iter();
        let note = items.find(|item| text(item, super::ALONE) == CHECKS);
        assert!(list(note.unwrap(), super::TRIED).is_empty(), "{name}");
        for words in ["Fix the failing checks", "pull request fail."] {
            assert!(!bench.heard(words), "{name} {words}");
        }
        assert!(bench.acts("task fix").is_empty(), "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_fix_canceled_before_its_turn_looked_at_the_task_is_thrown_away() {
    let bench = bench("alone-said-early", FIXES, HIGH);
    let flow = &bench.board.flow;
    let holder = crowded(&bench.board);
    bench
        .folder
        .write("checks", r#"{"name":"unit","conclusion":"FAILURE"}"#);
    bench.looks();
    let work = Work::read(crate::lanes::waits(&bench.card()).unwrap());
    on(&bench.board, ID, "message", r#"{"text":"Rename it"}"#);
    flow.begun(ID, work);
    bench.rests();
    assert!(crate::lanes::queued(&bench.card()));
    for words in ["Fix the failing checks", "pull request fail."] {
        assert!(!bench.heard(words), "{words}");
    }
    assert!(bench.acts("task fix").is_empty());
    emptied(&bench.board, &holder);
    bench.hears(&["Rename it"]);
    bench.board.stop();
}

#[test]
fn a_fix_stopped_in_the_queue_never_goes_before_a_later_message() {
    let bench = bench("alone-line-stopped", FIXES, HIGH);
    let store = &bench.board.flow.store;
    let holder = crowded(&bench.board);
    bench
        .folder
        .write("checks", r#"{"name":"unit","conclusion":"FAILURE"}"#);
    let before = parsed(r#"{"text":"Keep the label","images":[]}"#);
    store.change(ID, |card| card.set("unheard", before));
    bench.looks();
    assert!(crate::lanes::queued(&bench.card()));
    on(&bench.board, ID, "stop", "{}");
    emptied(&bench.board, &holder);
    bench.looks();
    bench.rests();
    let card = bench.card();
    assert!(card.is("column", "review") && card.is("state", "idle"));
    assert!(!crate::lanes::queued(&card) && !crate::fixing::alone(&card));
    assert_eq!((tries(&card, CHECKS), bench.notes(CHECKS).len()), (0, 1));
    on(&bench.board, ID, "message", r#"{"text":"Rename it"}"#);
    bench.hears(&["Keep the label", "Rename it"]);
    bench.rests();
    assert!(!bench.heard("Fix the failing checks"));
    bench.board.stop();
}

#[test]
fn a_fix_cut_by_a_restart_before_its_turn_is_not_said_when_the_task_goes_on() {
    for (name, before) in [("alone-cut-fix", ""), ("alone-cut-said", "Keep the label")] {
        let bench = bench(name, FIXES, HIGH);
        let store = &bench.board.flow.store;
        bench
            .folder
            .write("checks", r#"{"name":"unit","conclusion":"FAILURE"}"#);
        if !before.is_empty() {
            let held = parsed(&format!(r#"{{"text":"{before}","images":[]}}"#));
            store.change(ID, |card| card.set("unheard", held));
        }
        let mut cut = None;
        bench.held("on.view.2", || bench.looks(), || cut = Some(bench.card()));
        let woken = crate::waking::woken(cut.unwrap());
        let unheard = woken.0.get("unheard").map_or("", |held| text(held, "text"));
        assert_eq!(unheard, before, "{name}");
        assert_eq!(woken.is("state", "idle"), before.is_empty(), "{name}");
        assert_eq!(tries(&woken, CHECKS), 0, "{name}");
        let why = "The fix did not begin: the server restarted";
        let told = |item: &Value| text(item, "text") == why;
        assert!(woken.items().iter().any(told), "{name}");
        bench.rests();
        bench.board.stop();
    }
}

#[test]
fn a_fix_out_of_the_queue_cut_by_a_restart_takes_the_task_back_to_review() {
    for (name, before) in [("alone-cut-line", ""), ("alone-cut-both", "Keep the label")] {
        let bench = bench(name, FIXES, HIGH);
        let store = &bench.board.flow.store;
        let holder = crowded(&bench.board);
        bench
            .folder
            .write("checks", r#"{"name":"unit","conclusion":"FAILURE"}"#);
        store.change(ID, |card| {
            card.say("planState", "accepted");
            if !before.is_empty() {
                let held = format!(r#"{{"text":"{before}","images":[]}}"#);
                card.set("unheard", parsed(&held));
            }
        });
        bench.looks();
        assert!(crate::lanes::queued(&bench.card()), "{name}");
        let mut cut = None;
        bench.held(
            "on.view.2",
            || emptied(&bench.board, &holder),
            || cut = Some(bench.card()),
        );
        let cut = cut.unwrap();
        assert!(cut.is("column", "working"), "{name}");
        assert!(crate::starting::starts(&cut), "{name}");
        let woken = crate::waking::woken(cut);
        assert!(woken.is("column", "review"), "{name}");
        assert_eq!(super::rests(&woken), before.is_empty(), "{name}");
        assert!(super::mends(&woken, CHECKS), "{name}");
        bench.rests();
        bench.board.stop();
    }
}

#[test]
fn a_merge_github_took_right_before_a_restart_is_still_told_as_the_server_s() {
    for (name, hook) in [
        ("alone-cut-in", "on.merged.7"),
        ("alone-cut-queue", "queue"),
    ] {
        let bench = bench(name, MERGES, LOW);
        let flow = &bench.board.flow;
        let mut cut = None;
        bench.held(hook, || bench.looks(), || cut = Some(bench.card()));
        bench.rests();
        bench.folder.write("acts", "");
        bench.folder.write(AUDIT, "");
        flow.store.change(ID, |card| *card = cut.unwrap());
        flow.recover();
        bench.rests();
        if hook == "queue" {
            assert!(bench.acts("task merge").is_empty(), "{name}");
            bench.looks();
            bench.rests();
            bench.folder.write("state.7", "MERGED");
        }
        for _ in 0..2 {
            bench.looks();
            bench.rests();
        }
        assert_eq!(bench.merges(), 1, "{name}");
        let line = "C1 I1 R1 K1 = 4, autonomous";
        let act = format!("server task merge task={ID} method=squash pull=https://g/7 risk={line}");
        assert_eq!(bench.acts("task merge"), [act], "{name}");
        assert_eq!(
            bench.notes(MERGES),
            [
                "The server restarted while it merged pull request #7; GitHub did not confirm it yet"
                    .to_string(),
                format!("Pull request #7 merged without a review, the risk is low: {line}"),
            ],
            "{name}"
        );
        bench.board.stop();
    }
}

#[test]
fn what_a_person_does_while_the_try_is_kept_on_disk_still_stops_the_merge() {
    let writes = |bench: &Bench| {
        on(&bench.board, ID, "message", r#"{"text":"Rename it"}"#);
    };
    let turns_off = |bench: &Bench| {
        let squad = r#"{"id":"shop","name":"Shop","folders":[],"autonomy":"off"}"#;
        let projects = &bench.board.flow.projects;
        projects.put(Project(parsed(squad))).unwrap();
    };
    let opposes = |bench: &Bench| {
        let asked = opinions(r#"{"state":"CHANGES_REQUESTED"}"#, false);
        bench.folder.write("opinions", &asked);
    };
    let aims_elsewhere = |bench: &Bench| bench.folder.write("base", "develop");
    for (name, does) in [
        ("alone-kept-said", writes as fn(&Bench)),
        ("alone-kept-off", turns_off),
        ("alone-kept-opposed", opposes),
        ("alone-kept-base", aims_elsewhere),
    ] {
        let bench = bench(name, MERGES, LOW);
        let draft = bench.board.flow.data.join("cards.json.new");
        waited(|| bench.board.flow.data.join("cards.json").exists());
        bench.runs("", &["mkfifo", &draft.to_string_lossy()]);
        bench.looks();
        waited(|| {
            let due = bench.card().0.get("due").cloned();
            let asked = due.and_then(|due| due.get("asked").cloned());
            asked.is_some_and(|asked| asked != Value::Null)
        });
        does(&bench);
        assert!(!fs::read(&draft).unwrap().is_empty(), "{name}");
        bench.rests();
        assert_eq!(bench.merges(), 0, "{name}");
        assert!(bench.notes(MERGES).is_empty(), "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_try_that_could_not_be_kept_on_disk_never_reaches_github() {
    for (name, taken) in [
        ("alone-kept-full", "cards.json.new/x"),
        ("alone-sent-full", "sending"),
    ] {
        let bench = bench(name, MERGES, LOW);
        let data = &bench.board.flow.data;
        waited(|| data.join("cards.json").exists());
        let taken = data.join(taken);
        fs::create_dir_all(taken.parent().unwrap()).unwrap();
        fs::write(&taken, "").unwrap();
        for _ in 0..2 {
            bench.looks();
            bench.rests();
        }
        assert_eq!(bench.merges(), 0, "{name}");
        let notes = bench.notes(MERGES);
        let why = "The merge waits for you, it failed on its own: cannot";
        assert!(notes.len() == 1 && notes[0].starts_with(why), "{notes:?}");
        assert_eq!(bench.clicks_merge(), 200, "{name}");
        assert_eq!(bench.merges(), 1, "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_merge_a_restart_cut_before_it_was_sent_is_tried_again() {
    let next = r#"mv "$DIR/gate" "$DIR/on.view.$(( $(grep -c '^gh pr view' "$DIR/gh.log") + 2 ))""#;
    for (name, hook, sent) in [
        ("alone-unsent", "on.view.2", 0),
        ("alone-unsent-next", "gate", 1),
    ] {
        let bench = match sent {
            0 => bench(name, MERGES, LOW),
            _ => Bench::paired(name),
        };
        let flow = &bench.board.flow;
        if sent > 0 {
            bench.folder.write("on.merged.7", next);
        }
        let mut cut = None;
        bench.held(
            hook,
            || {
                bench.looks();
                bench.rests();
            },
            || {
                cut = Some(bench.card());
                let asked = opinions(r#"{"state":"CHANGES_REQUESTED"}"#, false);
                bench.folder.write("opinions", &asked);
            },
        );
        assert_eq!(bench.merges(), sent, "{name}");
        bench.folder.write("opinions", &opinions("", false));
        let cut = cut.unwrap();
        let asked = cut.0.get("due").and_then(|due| due.get("asked"));
        assert!(asked.is_some_and(|asked| *asked != Value::Null), "{name}");
        flow.store.change(ID, |card| *card = cut.clone());
        let old = flow.data.join("sending/old");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, "").unwrap();
        flow.recover();
        bench.rests();
        for _ in 0..2 {
            bench.looks();
            bench.rests();
        }
        assert_eq!(bench.merges(), sent + 1, "{name}");
        assert!(!old.exists(), "{name}");
        assert_eq!(bench.acts("task merge").len(), sent + 1, "{name}");
        let notes = bench.notes(MERGES);
        let told = |note: &String| note.contains("merged without a review");
        assert!(
            notes.len() == sent + 1 && notes.iter().all(told),
            "{notes:?}"
        );
        bench.board.stop();
    }
}

#[test]
fn a_fix_of_its_own_is_never_kept_without_the_work_it_waits_for() {
    for (name, full) in [("alone-kept-room", false), ("alone-kept-line", true)] {
        let bench = bench(name, FIXES, HIGH);
        let holder = full.then(|| crowded(&bench.board));
        bench
            .folder
            .write("checks", r#"{"name":"unit","conclusion":"FAILURE"}"#);
        let changes = bench.board.listeners.listen();
        bench.looks();
        if let Some(holder) = holder {
            assert!(crate::lanes::queued(&bench.card()), "{name}");
            emptied(&bench.board, &holder);
        }
        bench.hears(&["pull request fail."]);
        bench.rests();
        let all = changes.try_iter().map(|each| Card((*each).clone()));
        let own = all.filter(|card| card.id() == ID && crate::fixing::alone(card));
        let waits = |card: &Card| crate::starting::starts(card) || crate::lanes::queued(card);
        let kept: Vec<bool> = own
            .map(|card| waits(&card) || crate::fixing::has_begun(&card))
            .collect();
        assert!(!kept.is_empty() && kept.iter().all(|kept| *kept), "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_merge_told_right_before_a_restart_is_not_told_twice() {
    for (name, queue) in [("alone-twice-in", false), ("alone-twice-queue", true)] {
        let bench = bench(name, MERGES, LOW);
        let flow = &bench.board.flow;
        if queue {
            bench.folder.write("queue", "");
        }
        let changes = bench.board.listeners.listen();
        bench.looks();
        bench.rests();
        bench.folder.write("state.7", "MERGED");
        bench.looks();
        bench.rests();
        assert_eq!(bench.acts("task merge").len(), 1, "{name}");
        let held = |value: Option<&Value>| value.is_some_and(|value| *value != Value::Null);
        let waits = |card: &Card| {
            let mut items = card.items().iter();
            held(card.0.get("due").and_then(|due| due.get("asked")))
                || items.any(|item| held(item.get("taken")))
        };
        let all = changes.try_iter().map(|each| Card((*each).clone()));
        let cut = all.filter(|card| card.id() == ID && waits(card)).last();
        flow.store.change(ID, |card| *card = cut.unwrap());
        flow.recover();
        bench.rests();
        for _ in 0..2 {
            bench.looks();
            bench.rests();
        }
        assert_eq!(bench.merges(), 1, "{name}");
        assert_eq!(bench.acts("task merge").len(), 1, "{name}");
        assert!(!waits(&bench.card()), "{name}");
        let notes = bench.notes(MERGES);
        let last = notes.last().unwrap();
        assert!(last.contains("merged without a review"), "{name} {last}");
        bench.board.stop();
    }
}

#[test]
fn a_try_asked_of_github_is_on_the_task_at_every_moment_until_its_end_is_told() {
    for (name, file) in [
        ("alone-kept-in", ""),
        ("alone-kept-queue", "queue"),
        ("alone-kept-refused", "refuse"),
    ] {
        let bench = bench(name, MERGES, LOW);
        if !file.is_empty() {
            bench.folder.write(file, "");
        }
        let changes = bench.board.listeners.listen();
        bench.looks();
        bench.rests();
        bench.folder.write("state.7", "MERGED");
        bench.looks();
        bench.rests();
        let held = |value: Option<&Value>| value.is_some_and(|value| *value != Value::Null);
        let asked = |card: &Card| held(card.0.get("due").and_then(|due| due.get("asked")));
        let told = |card: &Card| {
            card.items().iter().any(|item| {
                let words = text(item, "text");
                let ended =
                    words.contains("merged without a review") || words.contains("it failed");
                held(item.get("taken")) || ended
            })
        };
        let all: Vec<Card> = changes
            .try_iter()
            .map(|each| Card((*each).clone()))
            .collect();
        let own = all.iter().filter(|card| card.id() == ID);
        let since: Vec<&Card> = own.skip_while(|card| !asked(card)).collect();
        assert!(since.len() > 1, "{name}");
        for card in since {
            assert!(asked(card) || told(card), "{name} {}", card.0.to_json());
        }
        bench.board.stop();
    }
}

#[test]
fn a_message_does_not_ask_again_for_a_merge_github_still_holds() {
    let bench = bench("alone-queued-talk", MERGES, LOW);
    bench.folder.write("queue", "");
    bench.looks();
    bench.rests();
    let store = &bench.board.flow.store;
    store.change(ID, |card| card.push(spoken("user", "Is it in yet?")));
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 1);
    bench.folder.write("state.7", "MERGED");
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 1);
    assert_eq!(bench.acts("task merge").len(), 1);
    bench.board.stop();
}

#[test]
fn a_fix_that_waited_for_one_pull_request_is_not_spent_on_another() {
    let bench = Bench::paired("alone-line-other");
    let flow = &bench.board.flow;
    let check = |number: u8, state: &str| {
        let check = format!(r#"{{"name":"unit","conclusion":"{state}"}}"#);
        bench.folder.write(&format!("checks.{number}"), &check);
    };
    check(8, "FAILURE");
    for _ in 0..TRIES {
        bench.looks();
        bench.settles();
    }
    let holder = crowded(&bench.board);
    check(8, "PENDING");
    check(7, "FAILURE");
    bench.looks();
    assert!(crate::lanes::queued(&bench.card()));
    assert_eq!(bench.notes(CHECKS).len(), TRIES + 1);
    check(7, "SUCCESS");
    check(8, "FAILURE");
    assert!(flow.delivery.looked(flow, &bench.card()));
    emptied(&bench.board, &holder);
    let card = bench.card();
    assert!(!crate::lanes::queued(&card) && !crate::fixing::alone(&card));
    assert!(card.is("column", "review") && !flow.errands.on(ID));
    bench.looks();
    assert_eq!(bench.notes(CHECKS).len(), TRIES + 1);
    bench.board.stop();
}

#[test]
fn a_fix_said_after_an_older_message_still_tells_the_agent_what_to_do() {
    let bench = bench("alone-joined", FIXES, HIGH);
    bench.follows_origin("tree", 0);
    bench.logs_git();
    let flow = &bench.board.flow;
    let joined = "Keep the label\n\nResolve the conflict with the base branch";
    let said = flow.repaired(&bench.card(), joined.to_string()).unwrap();
    assert_eq!(said, joined);
    flow.store.change(ID, |card| {
        card.set("fixing", parsed(r#"{"what":"conflict","alone":true}"#));
    });
    let said = flow.repaired(&bench.card(), joined.to_string()).unwrap();
    assert!(
        said.starts_with("Keep the label\n\nThe pull request"),
        "{said}"
    );
    assert!(said.contains("git merge origin/main"), "{said}");
    assert!(bench.folder.read("git.log").contains("fetch"));
    bench.board.stop();
}

#[test]
fn a_click_github_refused_leaves_the_queued_merge_to_be_told() {
    let bench = bench("alone-queued-refused", MERGES, LOW);
    bench.folder.write("queue", "");
    bench.looks();
    bench.rests();
    assert_eq!(bench.notes(MERGES).len(), 1);
    bench.folder.write("refuse", "");
    assert_eq!(bench.clicks_merge(), 409);
    bench.rests();
    bench.folder.write("state.7", "MERGED");
    bench.looks();
    bench.rests();
    assert_eq!(bench.acts("server task merge").len(), 1);
    assert_eq!(bench.notes(MERGES).len(), 2);
    bench.board.stop();
}

#[test]
fn a_fix_that_ran_out_of_tries_asks_git_for_nothing() {
    let bench = bench("alone-spent", FIXES, HIGH);
    bench.folder.write("mergeable", "CONFLICTING");
    let flow = &bench.board.flow;
    assert!(flow.delivery.looked(flow, &bench.card()));
    flow.store.change(ID, |card| {
        for _ in 0..TRIES {
            card.push(fixed(CONFLICT, " #7"));
        }
    });
    bench.logs_git();
    flow.presses_on(ID);
    assert!(!bench.folder.0.join("git.log").exists());
    flow.store
        .change(ID, |card| card.push(spoken("user", "Try again")));
    flow.presses_on(ID);
    assert!(bench.folder.read("git.log").contains("rev-parse HEAD"));
    assert_eq!(bench.notes(CONFLICT).len(), TRIES + 1);
    bench.board.stop();
}

#[test]
fn a_plan_approved_after_the_reading_still_calls_the_person_it_needs() {
    let bench = bench("alone-planned-later", MERGES, LOW);
    let approves = |plan: &str| {
        bench.board.flow.store.change(ID, |card| {
            card.push(item("plan", vec![("plan", string(plan))]));
            card.push(item("verdict", vec![("approved", Value::Bool(true))]));
        });
        bench.looks();
        bench.rests();
        bench.merges()
    };
    assert_eq!(approves("DD6: I1 D3 S1 T1 P1 B1 = 8, focused"), 0);
    assert_eq!(approves("DD6: I1 D1 S1 T1 P1 B1 = 6, light"), 1);
    bench.board.stop();
}

#[test]
fn another_pull_request_merged_at_another_commit_or_base_stops_the_others() {
    let landed = r#"echo MERGED > "$DIR/state.8""#;
    let release = format!(r#"{landed}; echo release > "$DIR/base.8""#);
    let other = format!(r#"{landed}; echo {} > "$DIR/head.8""#, "b".repeat(40));
    for (name, then, tries) in [
        ("alone-pair-landed", landed, 1),
        ("alone-pair-landed-other", other.as_str(), 0),
        ("alone-pair-landed-release", release.as_str(), 0),
    ] {
        let bench = Bench::paired(name);
        bench.folder.write("on.method", then);
        bench.looks();
        bench.rests();
        assert_eq!(bench.merges(), tries, "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_pull_request_already_merged_keeps_what_github_said_until_the_last_merge() {
    let bench = Bench::paired("alone-three-landed");
    bench.adds("app", 9);
    bench.folder.write("state.8", "MERGED");
    let flow = &bench.board.flow;
    assert!(flow.delivery.looked(flow, &bench.card()));
    flow.store.change(ID, |card| {
        let mut trees = list(&card.0, "trees").to_vec();
        if let Some(pull) = within(&mut trees[1], "pull") {
            set(pull, "head", string("b".repeat(40)));
        }
        card.set("trees", Value::Array(trees));
    });
    flow.presses_on(ID);
    bench.rests();
    assert_eq!(bench.merges(), 2);
    bench.board.stop();
}

#[test]
fn a_pull_request_back_at_a_commit_that_was_refused_is_not_tried_again() {
    let bench = bench("alone-back-refused", MERGES, LOW);
    bench.folder.write("refuse", "");
    bench.looks();
    bench.rests();
    let flow = &bench.board.flow;
    flow.store.change(ID, |card| {
        let mut trees = list(&card.0, "trees").to_vec();
        if let Some(pull) = within(&mut trees[0], "pull") {
            set(pull, "head", string("b".repeat(40)));
        }
        card.set("trees", Value::Array(trees));
    });
    flow.presses_on(ID);
    bench.rests();
    assert_eq!(bench.merges(), 1);
    fs::remove_file(bench.folder.0.join("refuse")).unwrap();
    flow.store
        .change(ID, |card| card.push(spoken("user", "Why was it refused?")));
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 1);
    assert_eq!(bench.clicks_merge(), 200);
    assert_eq!(bench.merges(), 2);
    bench.board.stop();
}

#[test]
fn a_conflict_that_comes_while_the_checks_wait_their_turn_is_fixed_first() {
    let bench = bench("alone-conflict-late", FIXES, HIGH);
    let failing = r#"{"name":"unit","conclusion":"FAILURE"}"#;
    bench.folder.write("checks", failing);
    let flow = &bench.board.flow;
    assert!(flow.delivery.looked(flow, &bench.card()));
    bench.changes_before_the_fix(|| {
        bench.folder.write("mergeable", "CONFLICTING");
        assert!(flow.delivery.looked(flow, &bench.card()));
    });
    assert!(bench.notes(CHECKS).is_empty());
    bench.looks();
    assert_eq!(bench.notes(CONFLICT).len(), 1);
    bench.board.stop();
}

#[test]
fn the_tries_of_one_pull_request_are_not_counted_for_another() {
    let bench = Bench::paired("alone-pair-tries");
    let flow = &bench.board.flow;
    let check = |number: u8, state: &str| {
        let check = format!(r#"{{"name":"unit","conclusion":"{state}"}}"#);
        bench.folder.write(&format!("checks.{number}"), &check);
    };
    check(7, "FAILURE");
    assert!(flow.delivery.looked(flow, &bench.card()));
    check(7, "PENDING");
    check(8, "FAILURE");
    for at in 1..=TRIES {
        bench.looks();
        assert_eq!(bench.notes(CHECKS).len(), at);
        bench.settles();
    }
    check(8, "SUCCESS");
    check(7, "FAILURE");
    bench.looks();
    let notes = bench.notes(CHECKS);
    assert_eq!(notes.len(), TRIES + 1);
    assert!(notes[TRIES].contains("try 1 of 2, risk C1"), "{notes:?}");
    bench.settles();
    check(8, "FAILURE");
    bench.looks();
    assert_eq!(bench.notes(CHECKS).len(), TRIES + 2);
    bench.board.stop();
}

#[test]
fn a_merge_someone_holds_on_github_reads_no_tree() {
    let bench = bench("alone-held-early", MERGES, LOW);
    let asked = opinions(r#"{"state":"CHANGES_REQUESTED"}"#, false);
    bench.folder.write("opinions", &asked);
    bench.logs_git();
    bench.looks();
    bench.rests();
    assert!(bench.folder.read("gh.log").contains("graphql"));
    let read = bench.folder.read("git.log");
    assert!(!read.contains("status") && !read.contains("diff"), "{read}");
    bench.folder.write("opinions", &opinions("", false));
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 1);
    assert!(bench.folder.read("git.log").contains("status"));
    bench.board.stop();
}

#[test]
fn a_new_address_gives_no_new_try_to_a_commit_that_was_refused() {
    let bench = bench("alone-refused-renamed", MERGES, LOW);
    bench.folder.write("refuse", "");
    bench.looks();
    bench.rests();
    bench.folder.write("moved", "new/");
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 1);
    assert_eq!(bench.notes(MERGES).len(), 1);
    bench.board.stop();
}

#[test]
fn a_fix_waits_while_github_does_not_tell_the_commit_of_the_pull_request() {
    let bench = bench("alone-headless", FIXES, HIGH);
    bench.folder.write("mergeable", "CONFLICTING");
    bench.folder.write("head", "not a commit");
    bench.looks();
    assert!(bench.notes(CONFLICT).is_empty());
    fs::remove_file(bench.folder.0.join("head")).unwrap();
    bench.looks();
    assert_eq!(bench.notes(CONFLICT).len(), 1);
    bench.board.stop();
}

#[test]
fn nothing_more_is_asked_once_the_last_try_failed() {
    let bench = Bench::paired("alone-last-try");
    bench.folder.write("always", "");
    bench.looks();
    bench.rests();
    let log = bench.folder.read("gh.log");
    let after = log.rsplit("gh pr merge").next().unwrap();
    assert_eq!(bench.merges(), 3);
    assert_eq!(after.matches("gh pr view").count(), 1, "{log}");
    assert!(!after.contains("graphql"), "{log}");
    bench.board.stop();
}

#[test]
fn only_a_check_that_ran_and_passed_gives_the_tries_back() {
    let bench = bench("alone-stale-checks", FIXES, HIGH);
    let flow = &bench.board.flow;
    let sees = |state: &str| {
        let check = format!(r#"{{"name":"unit","conclusion":"{state}"}}"#);
        bench.folder.write("checks", &check);
        assert!(flow.delivery.looked(flow, &bench.card()));
    };
    sees("FAILURE");
    flow.store.change(ID, |card| {
        for _ in 0..TRIES {
            card.push(fixed(CHECKS, " #7"));
        }
    });
    for state in ["STALE", "ACTION_REQUIRED", "ELSE", "SKIPPED", "NEUTRAL"] {
        sees(state);
        sees("FAILURE");
        assert_eq!(tries(&bench.card(), CHECKS), TRIES, "{state}");
    }
    sees("SUCCESS");
    sees("FAILURE");
    assert_eq!(tries(&bench.card(), CHECKS), 0);
    bench.board.stop();
}

#[test]
fn a_submodule_read_at_a_commit_that_was_not_sent_waits() {
    let bench = bench("alone-submodule", MERGES, LOW);
    repository(&bench.folder.0.join("tree/lib"));
    let sends = || {
        bench.runs("tree", &["git", "add", "lib"]);
        bench.runs("tree", &["git", "commit", "--quiet", "-m", "lib"]);
    };
    sends();
    let next = ["git", "commit", "--quiet", "--allow-empty", "-m", "next"];
    bench.runs("tree/lib", &next);
    bench.read();
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    let read = bench.card();
    sends();
    bench.read();
    assert_eq!(read.0.get("gate"), bench.card().0.get("gate"));
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 1);
    bench.board.stop();
}

#[test]
fn a_commit_made_while_a_fix_waits_its_turn_leaves_it_for_the_next_look() {
    let bench = bench("alone-stale-late", MERGES, HIGH);
    bench.folder.write("mergeable", "CONFLICTING");
    let flow = &bench.board.flow;
    flow.delivery.looked(flow, &bench.card());
    let line = ["git", "commit", "--quiet", "--allow-empty", "-m", "late"];
    bench.runs("tree", &line);
    flow.mends_pull(ID, CONFLICT);
    assert!(bench.notes(CONFLICT).is_empty());
    bench.looks();
    assert_eq!(bench.notes(CONFLICT).len(), 1);
    bench.board.stop();
}

#[test]
fn a_squad_turned_off_while_a_fix_waits_its_turn_starts_nothing() {
    let bench = bench("alone-off-late", MERGES, HIGH);
    bench.folder.write("mergeable", "CONFLICTING");
    let flow = &bench.board.flow;
    flow.delivery.looked(flow, &bench.card());
    bench.changes_before_the_fix(|| {
        let squad = r#"{"id":"shop","name":"Shop","folders":[],"autonomy":"off"}"#;
        flow.projects.put(Project(parsed(squad))).unwrap();
    });
    assert!(bench.notes(CONFLICT).is_empty());
    assert!(bench.acts("task fix").is_empty());
    bench.board.stop();
}

#[test]
fn a_squad_that_turns_it_off_or_a_comment_between_two_tries_stops_the_merge() {
    for (name, off) in [("alone-flaky-off", true), ("alone-flaky-talk", false)] {
        let bench = bench(name, MERGES, LOW);
        bench.folder.write("flaky", r#"touch "$DIR/failed""#);
        bench.looks();
        waited(|| bench.folder.0.join("failed").exists());
        let flow = &bench.board.flow;
        if off {
            let squad = r#"{"id":"shop","name":"Shop","folders":[],"autonomy":"off"}"#;
            flow.projects.put(Project(parsed(squad))).unwrap();
        } else {
            let thread = r#"[{"id":"t","path":"a.ts","comments":[{"id":"c","text":"Why?"}]}]"#;
            flow.store
                .change(ID, |card| card.set("threads", parsed(thread)));
        }
        bench.rests();
        assert_eq!(bench.merges(), 1, "{name}");
        bench.board.stop();
    }
}

#[test]
fn a_merge_waits_until_github_says_how_the_repository_merges() {
    let bench = bench("alone-method", MERGES, LOW);
    bench.folder.write("lost", "");
    bench.looks();
    bench.rests();
    fs::remove_file(bench.folder.0.join("lost")).unwrap();
    bench.folder.write("method", "QUEUE");
    bench.looks();
    bench.rests();
    assert_eq!(bench.merges(), 0);
    assert!(bench.notes(MERGES).is_empty());
    bench.folder.write("method", "REBASE");
    bench.looks();
    waited(|| bench.merges() == 1);
    bench.rests();
    assert!(
        bench
            .folder
            .read("gh.log")
            .contains("gh pr merge 7 --rebase")
    );
    bench.board.stop();
}

#[test]
fn what_github_said_before_it_stopped_answering_starts_no_fix() {
    let bench = bench("alone-down", FIXES, HIGH);
    bench.folder.write("mergeable", "CONFLICTING");
    let flow = &bench.board.flow;
    flow.delivery.looked(flow, &bench.card());
    bench.folder.write("down", "");
    bench.looks();
    assert!(bench.notes(CONFLICT).is_empty());
    fs::remove_file(bench.folder.0.join("down")).unwrap();
    bench.looks();
    assert_eq!(bench.notes(CONFLICT).len(), 1);
    bench.board.stop();
}

#[test]
fn a_trouble_in_another_repository_gives_no_new_tries_to_the_one_that_ran_out() {
    let mut card = Card::blank("c", vec![("worktree", string("/w"))]);
    let seen = |card: &mut Card, api: &str, web: &str| {
        let tree = |name: &str, state: &str| {
            format!(
                r#"{{"name":"{name}","path":"/w/{name}","pull":{{"number":7,"state":"OPEN","mergeable":"{state}"}}}}"#
            )
        };
        let trees = format!("[{},{}]", tree("api", api), tree("web", web));
        card.set("trees", parsed(&trees));
        noticed(card);
    };
    seen(&mut card, "CONFLICTING", "MERGEABLE");
    for _ in 0..TRIES {
        card.push(fixed(CONFLICT, "api #7"));
    }
    seen(&mut card, "CONFLICTING", "CONFLICTING");
    assert_eq!(tries(&card, CONFLICT), TRIES);
    seen(&mut card, "MERGEABLE", "CONFLICTING");
    assert_eq!(tries(&card, CONFLICT), 0);
}

#[test]
fn a_queued_merge_seen_done_right_before_a_restart_is_still_told_as_the_server_s() {
    let bench = bench("alone-queue-cut", MERGES, LOW);
    let flow = &bench.board.flow;
    bench.folder.write("queue", "");
    bench.looks();
    bench.rests();
    bench.folder.write("state.7", "MERGED");
    assert!(flow.delivery.looked(flow, &bench.card()));
    assert!(bench.card().is("column", "done"));
    assert!(bench.acts("task merge").is_empty());
    flow.recover();
    bench.rests();
    assert_eq!(bench.acts("task merge").len(), 1);
    let notes = bench.notes(MERGES);
    assert!(notes.last().unwrap().contains("merged without a review"));
    flow.recover();
    bench.rests();
    assert_eq!(bench.acts("task merge").len(), 1);
    bench.board.stop();
}
