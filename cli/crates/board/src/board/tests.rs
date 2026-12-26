use super::{Asked, route};
use crate::catalog;
use crate::people::Person;
use crate::testing::{Folk, Scratch, environment, parsed, repository};
use crate::value::{list, text, whole};
use crate::{Board, Heard, Opening};
use access::Role;
use json::Value;
use sdk::ports::Http;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use testkit::ScriptedHttp;

const AGENT: &str = r##"#!/bin/sh
case "$1" in title | priority | kind) cat > /dev/null; echo "$*" >> "$LOG.$1"; cat "$LOG.$1d" 2>/dev/null; exit ;; esac
echo "$*" >> "$LOG"
env | grep _PERSON= >> "$LOG.person"
prompt="$2"
said() { printf '%s\n' "$1"; }
finish() {
  said '{"type":"result","text":"Done.\nremember: uses sh","session":"s-1","usage":{"cost":0.1},"duration_ms":5}'
  said '{"type":"done","ok":true}'
}
said '{"type":"model","model":"a:one","effort":"medium"}'
said '{"type":"menu","entries":[{"name":"model","description":"d"}],"arguments":{"model":[{"name":"a:one"},{"name":"b:two"}]}}'
case "$prompt" in
  "") ;;
  *"The plan is approved"* | *"changed the steps"*) said '{"type":"text","text":"working"}' ;;
  *"The server restarted"*)
    said '{"type":"tool_use","id":"r1","name":"Bash","input":{"command":"git status"}}'
    said '{"type":"tool_result","id":"r1","name":"Bash","ok":true,"text":"clean"}'
    [ -f "$LOG.hold" ] && exec sleep 60
    finish ;;
  *"mend api"*) echo three > api/a.ts; finish ;;
  *consult*) said '{"type":"board","id":1,"kind":"read","tool":"list_tasks","arguments":{"words":"consult"}}' ;;
  *"go on"*) said '{"type":"text","text":"again"}'; finish ;;
  *dawdle*) while [ ! -f "$LOG.go" ]; do sleep 0.02; done; finish ;;
  *helper*)
    said '{"type":"agent_start","id":"explore-1","agent":"explore","label":"Look","prompt":"Look around"}'
    said '{"type":"tool_use","id":"c1","name":"Bash","input":{"command":"ls"},"thread":"explore-1"}'
    said '{"type":"permission","id":4,"tool":"Bash","input":{"command":"ls"},"from":"explore-1"}' ;;
  *apart*) said '{"type":"text","text":"on it"}'; said '{"type":"job","id":"bg_1","command":"make"}' ;;
  *yyy*) said '{"type":"session","session":"s-9"}'; said '{"type":"text","text":"on it"}'; exec sleep 60 ;;
  *zzz*) said '{"type":"text","text":"on it"}'; exec sleep 60 ;;
  *perm*) said '{"type":"permission","id":2,"tool":"Bash","input":{"command":"ls"}}' ;;
  *quiz*) said '{"type":"question","id":3,"questions":[{"header":"Pick","text":"Which?","choices":[{"label":"red"},{"label":"blue"}],"multi":false}]}' ;;
  *prototype*)
    drawing=p1 named=Prototype
    said '{"type":"tool_use","id":"p0","name":"Prototype","input":{"action":"show","drawing":"x.json","decisions":[{"name":"List","options":["Table","By day"]}]}}'
    said '{"type":"tool_result","id":"p0","name":"Prototype","ok":false,"text":"failed"}'
    said '{"type":"tool_use","id":"p1","name":"Prototype","input":{"action":"show"}}'
    hands="$(cd ../.. && pwd)/prototypes/$(basename "$PWD")/shown"
    mkdir -p "$hands" "$hands/../copies/api" .agents/prototype/api
    for at in 0 1; do printf '\211PNG\r\n\032\n%s' "$at" > "$hands/$at.png"; done
    case "$prompt" in *broken*) echo text > "$hands/1.png" ;; esac
    cp "$LOG.diff" "$hands/changes.diff" 2>/dev/null || printf 'diff --git a/a b/a\n' > "$hands/changes.diff"
    said '{"type":"prototype","shown":{"repository":"api","switch":"prototype_1a2b3c4d","width":1280,"height":800,"decisions":[{"name":"List","options":["Table","By day"]}],"shots":["0.png","1.png"],"patch":"changes.diff"}}'
    while [ ! -f "$hands/answer" ]; do sleep 0.02; done
    why=$(cat "$hands/answer"); rm -rf "$hands"
    if [ -n "$why" ]; then said '{"type":"tool_result","id":"p1","name":"Prototype","ok":false,"text":"refused"}'; finish; else
    said '{"type":"question","id":5,"tool":"Prototype","questions":[{"header":"List","text":"List","choices":[{"label":"Table","description":""},{"label":"By day","description":""}],"multi":false}]}'; fi ;;
  *redrawn*)
    drawing=d2
    said '{"type":"tool_use","id":"d1","name":"DrawScreen","input":{"screen":"<main>{{List}}</main>","width":1280,"height":800,"decisions":[{"name":"List","options":[{"name":"Table","html":"<table></table>"},{"name":"By day","html":"<ol></ol>"}]}]}}'
    said '{"type":"tool_result","id":"d1","name":"DrawScreen","ok":true,"text":"picked"}'
    said '{"type":"tool_use","id":"d2","name":"DrawScreen","input":{"screen":"<main>{{Filter}}{{List}}</main>","width":1280,"height":800,"decisions":[{"name":"List","options":[{"name":"By day","html":"<ol></ol>"}]},{"name":"Filter","options":[{"name":"Tabs","html":"<nav></nav>"},{"name":"Search","html":"<b></b>"}]}]}}'
    case "$prompt" in *early*) while [ ! -f "$LOG.go" ]; do sleep 0.02; done ;; esac
    said '{"type":"question","id":5,"tool":"DrawScreen","questions":[{"header":"Filter","text":"Filter","choices":[{"label":"Tabs","description":""},{"label":"Search","description":""}],"multi":false}]}' ;;
  *sketch*)
    drawing=d1
    said '{"type":"tool_use","id":"d1","name":"DrawScreen","input":{"screen":"<main>{{Filter}}{{List}}</main>","width":1280,"height":800,"decisions":[{"name":"List","options":[{"name":"Table","html":"<table></table>"},{"name":"By day","html":"<ol></ol>"}]},{"name":"Filter","options":[{"name":"Tabs","html":"<nav></nav>"},{"name":"Search","html":"<b></b>"}]}]}}'
    same='"questions":[{"header":"List","text":"List","choices":[{"label":"Table","description":""},{"label":"By day","description":""}],"multi":false},{"header":"Filter","text":"Filter","choices":[{"label":"Tabs","description":""},{"label":"Search","description":""}],"multi":false}]}'
    case "$prompt" in *early*) while [ ! -f "$LOG.go" ]; do sleep 0.02; done ;; esac
    case "$prompt" in *twin*) said '{"type":"question","id":4,"tool":null,'"$same" ;; esac
    said '{"type":"question","id":5,"tool":"DrawScreen",'"$same"
    case "$prompt" in *twofold*) said '{"type":"question","id":6,"questions":[{"header":"Pick","text":"Which?","choices":[{"label":"red"},{"label":"blue"}],"multi":false}]}' ;; esac ;;
  *plansteps*) said '{"type":"review","id":1,"pages":[{"name":"Plan","text":"# Refunds\n\n1. One\n2. Two\n3. Three"}]}' ;;
  *planfiles*) said '{"type":"review","id":1,"pages":[{"name":"a/AGENTS.md","text":"1. One\n2. Two"}]}' ;;
  *) said '{"type":"review","id":1,"pages":[{"name":"Plan","text":"# The plan"}]}' ;;
esac
while IFS= read -r line; do
  echo "$line" >> "$LOG"
  case "$line" in
    *'"verdict":"manual"'*)
      echo two > "$(find . -name a.ts | head -1)"
      finish ;;
    *'"type":"interrupt"'*) said '{"type":"done","ok":true}' ;;
    *'/model b:two'*)
      said '{"type":"done","ok":true}'
      said '{"type":"model","model":"b:two","effort":"low"}' ;;
    *'/connect a'*)
      said '{"type":"dialog","id":7,"kind":"signing","title":"Connect A"}'
      said '{"type":"link","url":"https://a.test","code":"AB"}' ;;
    *'"type":"permission"'*'"id":4'* | *'"id":4'*'"type":"permission"'*)
      said '{"type":"tool_result","id":"c1","name":"Bash","ok":true,"text":"a.ts","thread":"explore-1"}'
      said '{"type":"text","text":"Found it","thread":"explore-1"}'
      said '{"type":"agent_done","id":"explore-1","ok":true,"text":"Found it"}'
      finish ;;
    *'"type":"tell"'*)
      said '{"type":"carrying","thread":"explore-1"}'
      said '{"type":"agent_start","id":"explore-1","agent":"explore","label":"Look","prompt":"and there?"}'
      case "$line" in *wait*) ;; *)
        said '{"type":"text","text":"There too","thread":"explore-1"}'
        said '{"type":"agent_done","id":"explore-1","ok":true,"text":"There too"}'
        said '{"type":"done","line":"/agent","ok":true}' ;;
      esac ;;
    *'"thread":"explore-1"'*)
      said '{"type":"agent_done","id":"explore-1","ok":false,"text":"stopped"}'
      said '{"type":"done","line":"/agent","ok":true}' ;;
    *'"type":"look"'*)
      id=$(echo "$line" | sed 's/.*"id":\([0-9]*\).*/\1/')
      said '{"type":"log","id":'"$id"',"first":0,"from":0,"end":4,"text":"one!"}' ;;
    *'"type":"end"'*) said '{"type":"job","id":"bg_1","command":"make","exit":-1,"tail":"one!"}' ;;
    *'"type":"console"'*) said '{"type":"done","ok":true}' ;;
    *collapse*)
      said '{"type":"done","ok":true}'
      said '{"type":"carrying","thread":"explore-1"}'
      said '{"type":"done","line":"/agent","ok":false}' ;;
    *reawaken*)
      said '{"type":"done","ok":true}'
      said '{"type":"carrying","thread":"explore-1"}'
      while [ ! -f "$LOG.go" ]; do sleep 0.02; done
      said '{"type":"done","line":"/agent","ok":true}' ;;
    *dawdle*)
      while [ ! -f "$LOG.go" ]; do sleep 0.02; done
      finish ;;
    *stumble*) said '{"type":"done","ok":false}' ;;
    *mapped*)
      git init -q . && printf 'one\n' > a.ts && printf 'two\n' > b.ts
      mkdir -p .agents/browser && printf '\211PNG\r\n\032\nrest' > .agents/browser/after.png
      said '{"type":"tool_use","name":"ReviewMap","input":{"clusters":[{"name":"Save","changes":["Saves the card"],"files":["a.ts","gone.ts"],"captures":[{"after":".agents/browser/after.png"}]}]}}'
      said '{"type":"tool_result","name":"ReviewMap","ok":true,"text":"Recorded"}'
      finish ;;
    *'"id":5'*)
      said '{"type":"tool_result","id":"'"$drawing"'","name":"'"${named:-DrawScreen}"'","ok":true,"text":"picked"}'
      said '{"type":"review","id":1,"pages":[{"name":"Plan","text":"# The plan"}]}' ;;
    *'mend api'*) echo three > api/a.ts; finish ;;
    *'"type":"board"'* | *'"type":"message"'*) finish ;;
  esac
done
"##;

const GH: &str = r##"#!/bin/sh
echo "gh $*" >> "$LOG"
case "$2" in
  create) cat >> "$LOG"; touch "$LOG.created"; echo "$6" >> "$LOG.heads" ;;
  view)
    [ -f "$LOG.created" ] || exit 1
    number=$3
    case "$3" in task/*)
      number=1
      if [ -f "$LOG.heads" ]; then number=$(grep -m1 -nx "$3" "$LOG.heads" | cut -d: -f1); fi
      [ -n "$number" ] || exit 1 ;;
    esac
    echo '{"url":"https://g/'$number'","number":'$number',"state":"'$(cat "$LOG.state" 2>/dev/null || echo OPEN)'","additions":1,"deletions":1,"mergeable":"'$(cat "$LOG.mergeable" 2>/dev/null || echo MERGEABLE)'","headRefOid":"'$(git rev-parse HEAD)'","statusCheckRollup":['$(cat "$LOG.checks" 2>/dev/null || echo '{"conclusion":"SUCCESS"}')']}' ;;
  user) [ "$3" = "--jq" ] && echo someone || echo '{"login":"someone","name":"Someone","id":5}' ;;
  *) echo someone ;;
esac
"##;

struct Bench {
    folder: Scratch,
    board: Arc<Board>,
}

struct Ids;

impl sdk::ports::Random for Ids {
    fn token(&self, length: usize) -> String {
        "a".repeat(length)
    }

    fn uuid(&self) -> String {
        static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        format!("00000000-{count:04x}-4000-8000-000000000000")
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

fn opened(folder: &Scratch) -> Arc<Board> {
    opened_with(folder, Arc::new(ScriptedHttp::default()))
}

fn opened_with(folder: &Scratch, http: Arc<dyn Http>) -> Arc<Board> {
    for (name, script) in [("bin/agent", AGENT), ("bin/gh", GH)] {
        folder.write(name, script);
        let mode = fs::Permissions::from_mode(0o755);
        fs::set_permissions(folder.0.join(name), mode).unwrap();
    }
    let program = folder.0.join("bin/agent");
    let mut environment = environment();
    let path = format!("{}/bin:{}", folder.text(), environment[0].1);
    environment.push(("PATH".to_string(), path));
    let log = folder.0.join("log").to_string_lossy().into_owned();
    environment.push(("LOG".to_string(), log));
    for name in ["URL", "USER", "TOKEN"] {
        let kept = folder.read(&format!("jira.{name}"));
        if !kept.is_empty() {
            environment.push((format!("JIRA_{name}"), kept));
        }
    }
    Board::open(Opening {
        home: folder.0.join("home"),
        program,
        workspace: folder.0.clone(),
        environment,
        http,
        random: Arc::new(Ids),
        noted: noted(folder),
        people: Arc::new(Folk::with(&[("ana", Role::Admin), ("bia", Role::Viewer)])),
    })
    .unwrap()
}

fn bench(name: &str) -> Bench {
    let folder = Scratch::new(name);
    let board = opened(&folder);
    Bench { folder, board }
}

fn person(id: &str, role: Role, alone: bool) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_string(),
        role,
        alone,
    }
}

fn admin() -> Person {
    person("ana", Role::Admin, false)
}

fn call(board: &Board, who: &Person, (line, body): (&str, &str)) -> (u16, Value) {
    let (method, address) = line.split_once(' ').unwrap();
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let body = crate::testing::modeled((method, path), body);
    let body = crate::testing::read_from(board, path, &body);
    let asked = Asked {
        method,
        path,
        query,
        body: body.as_bytes(),
    };
    let reply = board.answer(&asked, who);
    (
        reply.status,
        parsed(&String::from_utf8(reply.body).unwrap()),
    )
}

fn call_of_nobody(board: &Board, who: &Person, (line, body): (&str, &str)) -> (u16, Value) {
    let id = line.split('/').nth(3).unwrap();
    let store = &board.flow.store;
    store.edit(id, |card| card.set("owner", Value::Null));
    call(board, who, (line, body))
}

fn until(board: &Board, id: &str, ready: impl Fn(&Value) -> bool) -> Value {
    let start = Instant::now();
    loop {
        let (_, state) = call(board, &admin(), ("GET /api/state", ""));
        let cards = list(&state, "cards");
        let card = cards.iter().find(|card| text(card, "id") == id).unwrap();
        if ready(card) {
            return card.clone();
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{}",
            card.to_json()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn kinds(card: &Value) -> Vec<&str> {
    list(card, "items")
        .iter()
        .map(|item| text(item, "kind"))
        .collect()
}

#[test]
fn addresses_lead_to_their_routes_and_nothing_else_does() {
    let id = "0000000a-0000-4000-8000-000000000000";
    let found = route("POST", &format!("/api/cards/{id}/move")).unwrap();
    assert_eq!(
        found,
        ("POST /api/cards/:id/move".to_string(), id.to_string())
    );
    for wrong in ["/api/cards/é", "/api/cards/../x", "/api/cards/123/move"] {
        assert_eq!(route("GET", wrong), None, "{wrong}");
    }
    assert_eq!(route("GET", &format!("/api/cards/{id}/Move")), None);
    let bench = bench("routes");
    assert_eq!(
        call(&bench.board, &admin(), ("GET /api/nowhere", "")).0,
        404
    );
    assert_eq!(
        call(&bench.board, &admin(), ("PUT /api/cards", "{}")).0,
        404
    );
}

fn started(folder: &Scratch, board: &Board) -> String {
    started_as(folder, board, "Ship it")
}

fn started_as(folder: &Scratch, board: &Board, title: &str) -> String {
    repository(&folder.0.join("repos/api"));
    let origin = folder.0.join("origin").to_string_lossy().into_owned();
    for line in [
        &["git", "clone", "-q", "--bare", "repos/api", "origin"][..],
        &["git", "-C", "repos/api", "remote", "add", "origin", &origin],
        &["git", "-C", "repos/api", "fetch", "-q", "origin"],
    ] {
        let ran = crate::testing::programs().run(line, &folder.0);
        assert!(ran.ok, "{}", ran.err);
    }
    let body = format!(r#"{{"name":"Shop","folders":["{}/repos"]}}"#, folder.text());
    let (status, project) = call(board, &admin(), ("POST /api/projects", &body));
    assert_eq!(status, 200, "{}", project.to_json());
    let body = format!(
        r#"{{"title":"{title}","project":"{}","effort":"low","start":true}}"#,
        text(&project, "id")
    );
    let (_, made) = call(board, &admin(), ("POST /api/cards", &body));
    text(&made, "id").to_string()
}

fn built(folder: &Scratch, board: &Board) -> String {
    let id = started(folder, board);
    until(board, &id, |card| text(card, "state") == "waiting");
    let line = format!("POST /api/cards/{id}/plan");
    call(board, &admin(), (&line, r#"{"choice":"accept"}"#));
    in_review(board, &id);
    id
}

fn told(board: &Board, id: &str, name: &str) -> String {
    let card = board.flow.card(id).unwrap();
    crate::reviewing::told(&card, name).to_string()
}

fn in_review(board: &Board, id: &str) {
    until(board, id, |card| text(card, "column") == "review");
    waited(|| board.working() == 0 && !told(board, id, "print").is_empty());
}

fn finishes(board: &Board, id: &str) -> Value {
    let (_, seen) = call(board, &admin(), (&format!("GET /api/cards/{id}/diff"), ""));
    let body = format!(r#"{{"print":"{}","on":true}}"#, text(&seen, "print"));
    let line = format!("POST /api/cards/{id}/reviewed");
    let (status, card) = call(board, &admin(), (&line, &body));
    assert_eq!(status, 200, "{}", card.to_json());
    waited(|| board.working() == 0);
    board.flow.card(id).unwrap().0
}

fn shows_what_changed(board: &Board, id: &str) {
    let (_, diff) = call(board, &admin(), (&format!("GET /api/cards/{id}/diff"), ""));
    assert!(text(&diff, "diff").contains("-one\n+two"));
    let asked = format!("GET /api/cards/{id}/files?q=A.T");
    let (_, files) = call(board, &admin(), (&asked, ""));
    assert_eq!(files.to_json(), r#"{"files":["api/a.ts"]}"#);
}

fn waits_for_a_review(board: &Board, id: &str) {
    waited(|| board.working() == 0);
    let card = board.flow.card(id).unwrap();
    assert!(!crate::reviewing::told(&card, "print").is_empty());
    assert!(card.0.get("opinion").is_none() && !crate::owing::owing(&card));
}

fn remote(folder: &Scratch) -> bool {
    let asked = ["git", "-C", "origin", "branch", "--list", "task/*"];
    !crate::testing::programs()
        .run(&asked, &folder.0)
        .out
        .is_empty()
}

fn remembers(board: &Board) {
    let (_, state) = call(board, &admin(), ("GET /api/state", ""));
    let shown = &list(&state, "projects")[0];
    assert_eq!(text(shown, "context"), "");
    assert!(!state.to_json().contains("uses sh"));
    let project = board.flow.projects.get(text(shown, "id")).unwrap();
    assert_eq!(crate::notes::listed(&project), "1. uses sh");
}

fn heard_everything(log: &str) {
    assert!(log.contains(
        "gh pr create --base main --head task/task-000000-ship-it --title Ship it --body-file -"
    ));
    assert!(log.contains("<details><summary>Plan</summary>\n\n# The plan"));
    assert!(log.contains("--permission-mode plan --effort low --trust-workspace"));
    assert!(
        log.contains(r#"{"type":"review","verdict":"manual","mode":"accept_edits","id":1}"#),
        "{log}"
    );
}

#[test]
fn a_task_is_planned_approved_worked_on_and_shown_as_it_goes() {
    let bench = bench("whole");
    let (board, folder) = (&bench.board, &bench.folder);
    let mut stream = board.listen(admin(), "language=pt");
    let id = started(folder, board);
    let card = until(board, &id, |card| text(card, "state") == "waiting");
    assert_eq!(
        (text(&card, "plan"), text(&card, "column")),
        ("# The plan", "planning")
    );
    assert_eq!(kinds(&card), ["note", "ask", "plan"]);
    let accept = (
        &*format!("POST /api/cards/{id}/plan"),
        r#"{"choice":"accept"}"#,
    );
    assert_eq!(call(board, &admin(), accept).0, 200);
    assert_eq!(call(board, &admin(), accept).0, 500);
    until(board, &id, |card| text(card, "column") == "review");
    waits_for_a_review(board, &id);
    assert!(!folder.read("log").contains("gh pr create") && !remote(folder));
    let card = finishes(board, &id);
    assert_eq!(card.get("added"), Some(&Value::Number(1.0)));
    let pull = card.get("pull").unwrap();
    assert_eq!(
        (text(pull, "url"), text(pull, "checks")),
        ("https://g/1", "passing")
    );
    assert_eq!(list(&card, "trees")[0].get("pull"), Some(pull));
    assert!(remote(folder));
    shows_what_changed(board, &id);
    heard_everything(&folder.read("log"));
    folder.write("log.state", "MERGED");
    board.flow.delivery.refresh(&board.flow);
    let card = until(board, &id, |card| text(card, "column") == "done");
    let stays = list(&card, "stays").iter();
    let stays: Vec<_> = stays.map(|stay| text(stay, "column")).collect();
    assert_eq!(stays, ["backlog", "planning", "working", "review", "done"]);
    assert!(!std::path::Path::new(text(&card, "worktree")).exists());
    remembers(board);
    let mut said = Vec::new();
    while let Heard::Said(text) = stream.next(Duration::ZERO) {
        said.push(text);
    }
    assert!(said.len() > 3);
    let last = said.iter().rfind(|text| text.contains("# The plan"));
    let opened = r#""kind":"pull","event":"opened","number":1,"url":"https://g/1","repo":"api""#;
    assert!(last.unwrap().contains(opened), "{last:?}");
}

fn events(card: &Value) -> Vec<(String, bool)> {
    let pulls = list(card, "items").iter();
    let pulls = pulls.filter(|item| text(item, "kind") == "pull");
    let told = |item: &Value| {
        let settled = item.get("settled").is_some();
        (text(item, "event").to_string(), settled)
    };
    pulls.map(told).collect()
}

#[test]
fn a_conflict_and_a_failing_check_are_events_the_agent_settles_when_asked() {
    let bench = bench("trouble");
    let (board, folder) = (&bench.board, &bench.folder);
    folder.write("log.mergeable", "UNKNOWN");
    let id = built(folder, board);
    finishes(board, &id);
    let look = || {
        let card = board.flow.card(&id).unwrap();
        board.flow.delivery.looked(&board.flow, &card);
        until(board, &id, |_| true)
    };
    let fix = format!("POST /api/cards/{id}/fix");
    let resolve = (&*fix, r#"{"what":"conflict"}"#);
    assert_eq!(events(&look()).len(), 1);
    assert_eq!(call(board, &admin(), resolve).0, 409);
    folder.write("log.mergeable", "CONFLICTING");
    assert_eq!(events(&look())[1], ("conflict".to_string(), false));
    let merge = format!("POST /api/cards/{id}/merge");
    let (status, told) = call(board, &admin(), (&merge, r#"{"method":"merge"}"#));
    assert_eq!(status, 409);
    assert!(text(&told, "error").contains("resolve the conflict first"));
    assert_eq!(call(board, &approver(), resolve).0, 403);
    assert_eq!(call(board, &admin(), resolve).0, 200);
    waited(|| folder.read("log").contains("git merge origin/main"));
    let card = until(board, &id, |card| {
        text(card, "state") == "idle" && card.get("fixing").is_none_or(|each| *each == Value::Null)
    });
    let sent = folder.read("log");
    let sent = sent.rsplit("git merge origin/main").next().unwrap();
    assert!(sent.contains(r#""mode":"accept_edits""#), "{sent}");
    waited(|| board.flow.card(&id).unwrap().is("mode", "default"));
    let asked = list(&card, "items")
        .iter()
        .rfind(|item| text(item, "kind") == "user");
    assert_eq!(
        text(asked.unwrap(), "text"),
        "Resolve the conflict with the base branch"
    );
    folder.write("log.mergeable", "MERGEABLE");
    folder.write("log.checks", r#"{"name":"unit","status":"IN_PROGRESS"}"#);
    assert_eq!(events(&look())[1], ("conflict".to_string(), true));
    folder.write(
        "log.checks",
        r#"{"name":"unit","conclusion":"FAILURE","detailsUrl":"https://ci/1"}"#,
    );
    assert_eq!(events(&look())[2], ("checksFailed".to_string(), false));
    assert_eq!(call(board, &admin(), (&fix, r#"{"what":"checks"}"#)).0, 200);
    waited(|| folder.read("log").contains("unit https://ci/1"));
    folder.write("log.checks", r#"{"name":"unit","conclusion":"SUCCESS"}"#);
    until(board, &id, |card| text(card, "state") == "idle");
    assert_eq!(events(&look())[2], ("checksFailed".to_string(), true));
    board.stop();
}

#[test]
fn whoever_may_not_is_told_so_and_another_s_task_does_not_exist() {
    let bench = bench("roles");
    let board = &bench.board;
    let (ana, bia) = (
        person("ana", Role::Operator, true),
        person("bia", Role::Operator, true),
    );
    let (_, made) = call(board, &ana, ("POST /api/cards", r#"{"title":"Mine"}"#));
    let path = format!("PATCH /api/cards/{}", text(&made, "id"));
    let body = r#"{"title":"Taken"}"#;
    assert_eq!(call(board, &bia, (&path, body)).0, 404);
    assert_eq!(call(board, &ana, (&path, body)).0, 200);
    let viewer = person("davi", Role::Viewer, false);
    assert_eq!(call(board, &viewer, (&path, body)).0, 403);
    assert_eq!(
        call(board, &ana, ("POST /api/console", r#"{"text":"!id"}"#)).0,
        403
    );
    let (_, state) = call(board, &bia, ("GET /api/state", ""));
    assert!(list(&state, "cards").is_empty());
    assert_eq!(state.get("console"), Some(&Value::Null));
}

fn restarted(folder: &Scratch, board: Arc<Board>) -> Arc<Board> {
    board.stop();
    drop(board);
    opened(folder)
}

fn begun(board: &Board, title: &str) -> String {
    let body = format!(r#"{{"title":"{title}","start":true}}"#);
    let (_, made) = call(board, &admin(), ("POST /api/cards", &body));
    let id = text(&made, "id").to_string();
    until(board, &id, |card| kinds(card).contains(&"text"));
    id
}

fn runs(folder: &Scratch) -> usize {
    let log = folder.read("log");
    let prompted = |line: &&str| line.starts_with("-p ") && !line.starts_with("-p  ");
    log.lines().filter(prompted).count()
}

fn restarts(card: &Value) -> usize {
    let items = list(card, "items").iter();
    items
        .filter(|item| text(item, "about") == "restart")
        .count()
}

fn last(card: &Value) -> &str {
    text(list(card, "items").last().unwrap(), "text")
}

fn hurry(board: &Board, id: &str) -> u64 {
    let lane = |card: &Value| card.get("lane").cloned().unwrap_or(Value::Null);
    let card = until(board, id, |card| whole(&lane(card), "after") > Some(0));
    let wait = whole(&lane(&card), "after").unwrap() as u64 - crate::machine::now();
    std::thread::sleep(Duration::from_millis(1200));
    assert!(board.flow.card(id).unwrap().is("state", "idle"));
    assert_eq!(board.working(), 0);
    board.flow.store.edit(id, |card| {
        let mut lane = lane(&card.0);
        crate::value::set(&mut lane, "after", Value::Number(0.0));
        card.set("lane", lane);
    });
    wait
}

#[test]
fn a_task_cut_again_and_again_waits_longer_each_time_and_stops_after_three_tries() {
    let Bench { folder, board } = bench("middle");
    let id = begun(&board, "zzz here");
    let before = runs(&folder);
    let mut board = restarted(&folder, board);
    let resumed = |board: &Board, count: usize| {
        let card = until(board, &id, |card| {
            text(card, "state") == "running" && kinds(card).last() == Some(&"text")
        });
        assert!(restarts(&card) == count && !kinds(&card).contains(&"error"));
        assert!(
            folder
                .read("home/board/cards.json")
                .matches(r#""about":"restart""#)
                .count()
                >= count
        );
        assert_eq!((runs(&folder), board.working()), (before + count, 1));
    };
    resumed(&board, 1);
    let mut waits = Vec::new();
    for count in 2..=3 {
        board = restarted(&folder, board);
        waits.push(hurry(&board, &id));
        resumed(&board, count);
    }
    assert!(waits[0] > 50_000 && waits[1] > waits[0] * 4);
    let board = restarted(&folder, board);
    let card = until(&board, &id, |card| last(card).contains("3 tries"));
    assert_eq!((text(&card, "state"), restarts(&card)), ("failed", 3));
    let say = format!("POST /api/cards/{id}/message");
    call(&board, &admin(), (&say, r#"{"text":"go on"}"#));
    until(&board, &id, |card| text(card, "state") == "idle");
    assert!(folder.read("log").contains("Conversation so far:"));
}

#[test]
fn a_task_that_waits_to_resume_goes_on_at_once_when_the_person_writes() {
    let Bench { folder, board } = bench("sooner");
    let id = begun(&board, "zzz here");
    let board = restarted(&folder, board);
    until(&board, &id, |card| text(card, "state") == "running");
    let board = restarted(&folder, board);
    until(&board, &id, |card| {
        card.get("lane").is_some_and(|lane| *lane != Value::Null)
    });
    let say = format!("POST /api/cards/{id}/message");
    call(&board, &admin(), (&say, r#"{"text":"go on"}"#));
    until(&board, &id, |card| kinds(card).contains(&"result"));
}

#[test]
fn with_the_switch_off_a_cut_task_waits_for_the_person_and_only_an_administrator_turns_it() {
    let Bench { folder, board } = bench("switch");
    let id = begun(&board, "yyy here");
    let off = ("PUT /api/server/restart", r#"{"resume":false}"#);
    assert_eq!(call(&board, &operator(), off).0, 403);
    assert_eq!(
        call(&board, &admin(), ("PUT /api/server/restart", "{}")).0,
        400
    );
    let told = call(&board, &admin(), off).1;
    assert_eq!(told.get("resume"), Some(&Value::Bool(false)));
    let board = restarted(&folder, board);
    std::thread::sleep(Duration::from_millis(1500));
    let card = board.flow.card(&id).unwrap();
    assert!(card.is("state", "failed") && last(&card.0).starts_with("The server stopped"));
    assert!(!folder.read("log").contains("--resume"));
    assert!(folder.read("acts").contains("resume change"));
}

#[test]
fn a_task_cut_mid_turn_goes_on_by_itself_in_the_conversation_the_agent_kept() {
    let Bench { folder, board } = bench("kept");
    let id = begun(&board, "yyy here");
    assert_eq!(board.working(), 1);
    let board = restarted(&folder, board);
    let card = until(&board, &id, |card| kinds(card).contains(&"result"));
    let said = kinds(&card);
    assert!(!said.contains(&"error") && !said.contains(&"user"));
    assert_eq!(restarts(&card), 1);
    let log = folder.read("log");
    let line = log.lines().find(|line| line.contains("--resume s-9"));
    let line = line.unwrap();
    assert!(line.contains("-p The server restarted") && line.contains("background command"));
    assert!(line.contains("--permission-mode plan") && line.contains(r#""id":"ana""#));
    waited(|| board.working() == 0);
    board.stop();
}

#[test]
fn interrupted_tasks_go_on_up_to_the_limit_and_the_others_wait_without_counting_as_work() {
    let Bench { folder, board } = bench("several");
    folder.write("log.hold", "");
    let ids: Vec<String> = (0..4)
        .map(|at| begun(&board, &format!("yyy {at}")))
        .collect();
    let limit = r#"{"lane":"planning","limit":2}"#;
    assert_eq!(call(&board, &admin(), ("PUT /api/server", limit)).0, 200);
    let board = restarted(&folder, board);
    let count = |board: &Board, wanted: &str| {
        let cards = ids.iter().map(|id| board.flow.card(id).unwrap());
        cards.filter(|card| card.is("state", wanted)).count()
    };
    waited(|| count(&board, "running") == 2);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!((count(&board, "running"), count(&board, "idle")), (2, 2));
    assert_eq!(board.working(), 2);
    let queued = |id: &&String| {
        let card = board.flow.card(id).unwrap();
        crate::lanes::queued(&card)
    };
    let waiting: Vec<&String> = ids.iter().filter(queued).collect();
    assert_eq!(waiting.len(), 2);
    let say = format!("POST /api/cards/{}/move", waiting[0]);
    let (status, _) = call(&board, &admin(), (&say, r#"{"column":"done"}"#));
    assert_eq!(status, 200);
    let running = ids.iter().filter(|id| board.flow.runner.running(id));
    let stopped: Vec<&String> = running.collect();
    fs::remove_file(folder.0.join("log.hold")).unwrap();
    let stop = format!("POST /api/cards/{}/stop", stopped[0]);
    call(&board, &admin(), (&stop, "{}"));
    until(&board, waiting[1], |card| kinds(card).contains(&"result"));
    let moved = board.flow.card(waiting[0]).unwrap();
    assert!(!crate::lanes::queued(&moved) && !kinds(&moved.0).contains(&"tool"));
    let board = restarted(&folder, board);
    hurry(&board, stopped[1]);
    let left = until(&board, stopped[1], |card| kinds(card).contains(&"result"));
    assert_eq!(restarts(&left), 2);
    board.stop();
}

#[test]
fn a_permission_or_a_question_cut_by_a_restart_is_asked_again_and_never_taken_as_given() {
    let Bench { folder, board } = bench("asked");
    let ids: Vec<String> = ["perm it", "quiz it"]
        .iter()
        .map(|title| {
            let body = format!(r#"{{"title":"{title}","start":true}}"#);
            let (_, made) = call(&board, &admin(), ("POST /api/cards", &body));
            let id = text(&made, "id").to_string();
            until(&board, &id, |card| text(card, "state") == "waiting");
            id
        })
        .collect();
    let before = runs(&folder);
    let board = restarted(&folder, board);
    let asks = |card: &Value| {
        let asks = list(card, "items").iter();
        let asks = asks.filter(|item| text(item, "kind") == "ask");
        assert!(asks.clone().all(|ask| ask.get("answer").is_none()));
        asks.map(|ask| text(ask, "status").to_string())
            .collect::<Vec<_>>()
    };
    for id in &ids {
        let asked = until(&board, id, |card| asks(card).len() == 2);
        assert_eq!(asks(&asked), ["expired", "pending"]);
        assert_eq!((text(&asked, "state"), restarts(&asked)), ("waiting", 1));
        let number = crate::value::whole(list(&asked, "items").last().unwrap(), "asked").unwrap();
        let stale = format!(r#"{{"asked":{number},"item":"","choice":"yes"}}"#);
        let line = format!("POST /api/cards/{id}/answer");
        assert_eq!(call(&board, &admin(), (&line, &stale)).0, 409);
    }
    assert_eq!(runs(&folder), before + 2);
    board.stop();
}

#[test]
fn a_task_without_its_folder_or_its_person_says_the_server_stopped_as_before() {
    for name in ["folder", "person"] {
        let Bench { folder, board } = bench(name);
        let id = begun(&board, "yyy here");
        if name == "folder" {
            let tree = board.flow.card(&id).unwrap();
            let tree = tree.text("worktree").to_string();
            board.stop();
            fs::remove_dir_all(tree).unwrap();
        } else {
            let gone = person("gone", Role::Operator, false);
            let gone = crate::queue::author(&gone);
            board.flow.store.edit(&id, |card| card.set("owner", gone));
        }
        let board = restarted(&folder, board);
        let card = board.flow.card(&id).unwrap();
        assert!(card.is("state", "failed") && restarts(&card.0) == 0);
        assert!(last(&card.0).starts_with("The server stopped"));
        assert!(!folder.read("log").contains("--resume"));
        board.stop();
    }
}

#[test]
fn a_plan_waiting_for_its_approval_still_waits_after_the_server_starts_again() {
    let Bench { folder, board } = bench("planned");
    let body = r#"{"title":"Ship it","start":true}"#;
    let (_, made) = call(&board, &admin(), ("POST /api/cards", body));
    let id = text(&made, "id").to_string();
    until(&board, &id, |card| text(card, "state") == "waiting");
    board.stop();
    drop(board);
    let board = opened(&folder);
    let card = until(&board, &id, |card| text(card, "state") == "waiting");
    assert_eq!(kinds(&card), ["note", "ask", "plan"]);
    assert_eq!(text(&list(&card, "items")[1], "status"), "expired");
    let accept = (
        &*format!("POST /api/cards/{id}/plan"),
        r#"{"choice":"accept"}"#,
    );
    assert_eq!(call(&board, &admin(), accept).0, 200);
    let card = until(&board, &id, |card| kinds(card).contains(&"verdict"));
    assert_eq!(text(&card, "column"), "working");
}

#[test]
fn every_change_is_noted_with_who_made_it_and_how_it_ended_but_never_its_words() {
    let bench = bench("acts");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = started(folder, board);
    until(board, &id, |card| text(card, "state") == "waiting");
    let route = |action: &str| format!("POST /api/cards/{id}/{action}");
    let viewer = person("bia", Role::Viewer, false);
    let accept = r#"{"choice":"accept"}"#;
    assert_eq!(call(board, &viewer, (&route("plan"), accept)).0, 403);
    let rui = person("rui", Role::Admin, false);
    assert_eq!(call_of_nobody(board, &rui, (&route("plan"), accept)).0, 200);
    assert_eq!(call_of_nobody(board, &rui, (&route("plan"), accept)).0, 500);
    until(board, &id, |card| text(card, "column") == "review");
    let said = r#"{"text":"secret words go on"}"#;
    assert_eq!(
        call_of_nobody(board, &rui, (&route("message"), said)).0,
        200
    );
    let command = r#"{"text":"/tools add jira TOKEN"}"#;
    call(board, &rui, ("POST /api/console", command));
    let acts = folder.read("acts");
    let found = |start: &str| acts.lines().any(|line| line.starts_with(start));
    for wanted in [
        "ana project create project=",
        &format!("ana task create task={id}"),
        "bia plan accept refused",
        "rui plan accept",
        "rui plan accept failed",
        "rui prompt",
        "rui command",
    ] {
        assert!(found(wanted), "{wanted}: {acts}");
    }
    assert!(acts.contains(" command=tools"), "{acts}");
    assert!(!acts.contains("secret words") && !acts.contains("TOKEN"));
    let log = folder.read("log");
    assert!(log.contains(r#"--by {"id":"ana","name":"ana","role":"admin","via":"web"}"#));
    assert!(log.contains(r#"{"type":"by","id":"rui","name":"rui","role":"admin","via":"web"}"#));
}

fn waited(ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_model_chosen_with_a_command_is_the_task_s_from_then_on() {
    let Bench { folder, board } = bench("model");
    waited(|| board.console.models() == ["a:one", "b:two"]);
    let body = r#"{"title":"go on","start":true}"#;
    let (_, made) = call(&board, &admin(), ("POST /api/cards", body));
    let id = text(&made, "id").to_string();
    until(&board, &id, |card| kinds(card).contains(&"result"));
    let address = format!("POST /api/cards/{id}/message");
    let chosen = r#"{"text":"/model b:two"}"#;
    call(&board, &admin(), (address.as_str(), chosen));
    let card = until(&board, &id, |card| text(card, "model") == "b:two");
    assert_eq!(text(&card, "effort"), "low");
    let before = folder.read("log").matches("-p ").count();
    until(&board, &id, |card| text(card, "state") == "idle");
    let more = r#"{"text":"and more"}"#;
    call(&board, &admin(), (address.as_str(), more));
    waited(|| folder.read("log").contains("and more"));
    assert_eq!(folder.read("log").matches("-p ").count(), before);
    board.stop();
}

#[test]
fn a_task_given_no_effort_keeps_none_of_its_own_and_runs_on_the_configured_one() {
    let Bench { folder, board } = bench("unset");
    let body = r#"{"title":"go on","start":true}"#;
    let (_, made) = call(&board, &admin(), ("POST /api/cards", body));
    assert_eq!(text(&made, "effort"), "");
    let id = text(&made, "id").to_string();
    until(&board, &id, |card| kinds(card).contains(&"result"));
    assert!(
        folder
            .read("log")
            .contains("--permission-mode plan --effort low --trust-workspace")
    );
    board.stop();
}

#[test]
fn a_task_runs_its_agents_on_what_was_chosen_for_it_and_starts_again_when_that_changes() {
    let Bench { folder, board } = bench("tiers");
    folder.write(
        "home/config.json",
        r#"{"model":"a:one","small_effort":"low"}"#,
    );
    waited(|| !board.console.models().is_empty());
    let (_, state) = call(&board, &admin(), ("GET /api/state", ""));
    assert!(state.get("tiers").is_none() && state.get("model").is_none());
    let body = r#"{"title":"go on","start":true,"tiers":{"review":{"model":"b:two","effort":"max"},"small":{"model":"c:gone"}}}"#;
    let (_, made) = call(&board, &admin(), ("POST /api/cards", body));
    let id = text(&made, "id").to_string();
    until(&board, &id, |card| kinds(card).contains(&"result"));
    let chosen = "--setting review_model=b:two --setting review_effort=max";
    assert!(folder.read("log").contains(chosen));
    assert!(!folder.read("log").contains("c:gone"));
    let changed = r#"{"tiers":{"execute":{"effort":"high"}}}"#;
    let route = format!("PATCH /api/cards/{id}");
    call(&board, &admin(), (&route, changed));
    let route = format!("POST /api/cards/{id}/message");
    call(&board, &admin(), (&route, r#"{"text":"go on"}"#));
    waited(|| folder.read("log").contains("--setting execute_effort=high"));
    assert_eq!(folder.read("log").matches(chosen).count(), 1);
    board.stop();
}

fn accepted(name: &str, tiers: &str) -> (Bench, Value, usize) {
    let bench = bench(name);
    let (folder, board) = (&bench.folder, &bench.board);
    folder.write("home/config.json", r#"{"model":"a:one","effort":"low"}"#);
    waited(|| !board.console.models().is_empty());
    let body = format!(r#"{{"title":"Save","start":true,"tiers":{tiers}}}"#);
    let (_, made) = call(board, &admin(), ("POST /api/cards", &body));
    let id = text(&made, "id").to_string();
    until(board, &id, |card| text(card, "state") == "waiting");
    let before = folder.read("log").matches("-p ").count();
    let route = format!("POST /api/cards/{id}/plan");
    let (status, _) = call(board, &admin(), (&route, r#"{"choice":"accept"}"#));
    assert_eq!(status, 200);
    let card = until(board, &id, |card| {
        text(card, "column") == "working" && text(card, "state") == "running"
            || text(card, "column") == "review"
    });
    waited(|| {
        let log = folder.read("log");
        log.contains("\"verdict\"") || log.contains("The plan is approved")
    });
    let started = folder.read("log").matches("-p ").count() - before;
    (bench, card, started)
}

#[test]
fn a_plan_accepted_is_built_by_the_model_of_the_build_when_it_is_another() {
    let tiers = r#"{"execute":{"model":"b:two","effort":"max"},"build_small":{"model":"b:two"}}"#;
    let (bench, card, started) = accepted("handed", tiers);
    assert_eq!(started, 1);
    assert_eq!(text(&card, "planState"), "accepted");
    let log = bench.folder.read("log");
    let last = &log[log.rfind("-p ").unwrap()..];
    assert!(last.contains("The plan is approved"), "{log}");
    assert!(
        log.contains("--model b:two") && log.contains("--effort max"),
        "{log}"
    );
    assert!(log.contains("small_model=b:two") && !log.contains("\"verdict\""));
    let verdicts = kinds(&card)
        .iter()
        .filter(|kind| **kind == "verdict")
        .count();
    assert_eq!(verdicts, 1);
    bench.board.stop();
}

#[test]
fn a_plan_accepted_goes_on_in_the_same_session_when_the_build_has_the_same_models() {
    let same = r#"{"execute":{"model":"a:one","effort":"low"},"review":{"model":"off"}}"#;
    let (bench, _, started) = accepted("same", same);
    assert_eq!(started, 0);
    let log = bench.folder.read("log");
    assert!(log.contains("\"verdict\"") && !log.contains("=off"));
    bench.board.stop();
}

#[test]
fn a_model_chosen_with_a_command_while_building_is_the_build_s() {
    let Bench { folder, board } = bench("built-model");
    waited(|| !board.console.models().is_empty());
    let (_, made) = call(&board, &admin(), ("POST /api/cards", r#"{"title":"x"}"#));
    let id = text(&made, "id").to_string();
    board.flow.store.change(&id, |card| {
        card.say("column", "review");
        card.say("planState", "accepted");
    });
    let route = format!("POST /api/cards/{id}/message");
    call(&board, &admin(), (&route, r#"{"text":"go on"}"#));
    until(&board, &id, |card| kinds(card).contains(&"result"));
    call(&board, &admin(), (&route, r#"{"text":"/model b:two"}"#));
    let card = until(&board, &id, |card| {
        let tiers = card.get("tiers").and_then(|tiers| tiers.get("execute"));
        tiers.is_some_and(|build| text(build, "model") == "b:two")
    });
    assert_eq!(text(&card, "model"), "a:one");
    let before = folder.read("log").matches("-p ").count();
    until(&board, &id, |card| text(card, "state") == "idle");
    call(&board, &admin(), (&route, r#"{"text":"and more"}"#));
    waited(|| folder.read("log").contains("and more"));
    assert_eq!(folder.read("log").matches("-p ").count(), before);
    board.stop();
}

#[test]
fn the_console_starts_with_no_effort_and_a_task_takes_only_a_model_that_is_offered() {
    let Bench { folder, board } = bench("default");
    waited(|| folder.read("log").contains("--permission-mode"));
    assert!(!folder.read("log").contains("--effort"));
    let patch = |model: &str| board.chosen_model(model).ok();
    waited(|| !board.console.models().is_empty());
    assert_eq!(
        (patch("b:two"), patch("c:gone")),
        (Some("b:two".to_string()), None)
    );
    board.stop();
}

#[test]
fn a_task_is_made_with_a_model_that_is_offered_or_not_at_all() {
    let bench = bench("modelless");
    let board = &bench.board;
    waited(|| !board.console.models().is_empty());
    for (model, why) in [("", "choose a model"), ("c:gone", "c:gone is not offered")] {
        let body = format!(r#"{{"title":"x","model":"{model}"}}"#);
        let (status, told) = call(board, &admin(), ("POST /api/cards", &body));
        assert_eq!(status, 400);
        assert!(text(&told, "error").contains(why), "{}", told.to_json());
    }
    assert!(board.flow.store.all().is_empty());
    board.stop();
}

#[test]
fn a_task_that_came_with_no_model_begins_only_once_it_has_one() {
    let bench = bench("asks-model");
    let board = &bench.board;
    waited(|| !board.console.models().is_empty());
    let (_, made) = call(board, &admin(), ("POST /api/cards", r#"{"title":"x"}"#));
    let id = text(&made, "id").to_string();
    board.flow.store.change(&id, |card| card.say("model", ""));
    let at = |act: &str| format!("POST /api/cards/{id}/{act}");
    for (act, body) in [
        ("start", ""),
        ("message", r#"{"text":"go"}"#),
        ("move", r#"{"column":"planning"}"#),
    ] {
        let (status, told) = call(board, &admin(), (&at(act), body));
        assert_eq!(status, 400, "{act}");
        assert!(text(&told, "error").contains("choose a model"));
    }
    let card = board.flow.store.get(&id).unwrap();
    assert_eq!(
        (card.text("column"), card.text("state")),
        ("backlog", "idle")
    );
    let patch = format!("PATCH /api/cards/{id}");
    call(board, &admin(), (&patch, r#"{"model":"b:two"}"#));
    assert_eq!(call(board, &admin(), (&at("start"), "")).0, 200);
    until(board, &id, |card| text(card, "column") == "planning");
    waited(|| bench.folder.read("log").contains("--model b:two"));
    board.stop();
}

#[test]
fn an_account_that_left_takes_its_models_out_of_the_list_and_only_its() {
    let bench = bench("left-models");
    let board = &bench.board;
    waited(|| board.console.models() == ["a:one", "b:two"]);
    board.console.left("/provider a");
    assert_eq!(board.console.models(), ["a:one", "b:two"]);
    board.console.left("/provider a off");
    assert_eq!(board.console.models(), ["b:two"]);
    board.console.left("/provider b off");
    assert!(board.console.models().is_empty());
    board.stop();
}

#[test]
fn every_route_that_is_not_a_look_is_noted() {
    let person = admin();
    for route in catalog::all().map(|action| action.route) {
        let call = crate::routes::Call {
            route,
            id: "c1",
            query: "",
            body: Value::Null,
            person: &person,
        };
        let named = crate::acts::of(&call, None).is_some();
        assert_eq!(named, !route.starts_with("GET "), "name {route} in acts.rs");
    }
}

fn asking(board: &Board, title: &str) -> String {
    let body = format!(r#"{{"title":"{title}","start":true}}"#);
    let (_, made) = call(board, &admin(), ("POST /api/cards", &body));
    let id = text(&made, "id").to_string();
    until(board, &id, |card| text(card, "state") == "waiting");
    id
}

fn approver() -> Person {
    person("ivo", Role::Approver, false)
}

fn operator() -> Person {
    person("olga", Role::Operator, false)
}

#[test]
fn an_approver_allows_or_refuses_a_permission_but_only_an_operator_says_what_to_do_instead() {
    let Bench { folder, board } = bench("instead");
    let route = |id: &str| format!("POST /api/cards/{id}/answer");
    let instead = r#"{"asked":2,"choice":"instead","text":"!echo reached"}"#;
    let first = asking(&board, "perm one");
    let (status, told) = call_of_nobody(&board, &approver(), (&route(&first), instead));
    assert_eq!(status, 403);
    assert!(
        text(&told, "error").contains("operator"),
        "{}",
        told.to_json()
    );
    assert!(!folder.read("log").contains("echo reached"));
    let no = r#"{"asked":2,"choice":"no"}"#;
    assert_eq!(
        call_of_nobody(&board, &approver(), (&route(&first), no)).0,
        200
    );
    waited(|| folder.read("log").contains(r#""allow":false,"id":2"#));
    let (_, told) = call(&board, &admin(), ("GET /api/state", ""));
    let of = |card: &&Value| text(card, "id") == first;
    let card = list(&told, "cards").iter().find(of).unwrap();
    let asked = |item: &&Value| text(item, "kind") == "ask";
    let ask = list(card, "items").iter().find(asked).unwrap();
    assert_eq!(text(ask, "choice"), "no");
    assert_eq!(
        ask.get("by").map(|by| text(by, "id")),
        Some(approver().id.as_str())
    );
    assert!(ask.get("settled").and_then(Value::as_f64) >= ask.get("at").and_then(Value::as_f64));
    let second = asking(&board, "perm two");
    let yes = r#"{"asked":2,"choice":"yes"}"#;
    assert_eq!(
        call_of_nobody(&board, &approver(), (&route(&second), yes)).0,
        200
    );
    let third = asking(&board, "perm three");
    let told = r#"{"asked":2,"choice":"instead","text":"use a fixture"}"#;
    assert_eq!(
        call_of_nobody(&board, &operator(), (&route(&third), told)).0,
        200
    );
    waited(|| folder.read("log").contains("use a fixture"));
    board.stop();
}

#[test]
fn an_approver_picks_an_offered_answer_but_only_an_operator_writes_one() {
    let Bench { folder, board } = bench("quiz");
    let id = asking(&board, "quiz one");
    let route = format!("POST /api/cards/{id}/answer");
    let written = r#"{"asked":3,"answers":[["!echo reached"]]}"#;
    assert_eq!(
        call_of_nobody(&board, &approver(), (&route, written)).0,
        403
    );
    let picked = r#"{"asked":3,"answers":[["blue"]]}"#;
    assert_eq!(call_of_nobody(&board, &approver(), (&route, picked)).0, 200);
    assert!(!folder.read("log").contains("echo reached"));
    let other = asking(&board, "quiz two");
    let route = format!("POST /api/cards/{other}/answer");
    assert_eq!(
        call_of_nobody(&board, &operator(), (&route, written)).0,
        200
    );
    waited(|| {
        folder
            .read("log")
            .contains(r#""answers":[["!echo reached"]]"#)
    });
    board.stop();
}

#[test]
fn an_approver_accepts_or_dismisses_a_plan_but_only_an_operator_keeps_it_planning() {
    let Bench { folder, board } = bench("keep");
    let id = asking(&board, "Ship it");
    let plan = format!("POST /api/cards/{id}/plan");
    let answer = format!("POST /api/cards/{id}/answer");
    for (route, body) in [
        (&plan, r#"{"choice":"keep","feedback":"!echo reached"}"#),
        (&plan, r#"{"choice":"keep"}"#),
        (
            &plan,
            r#"{"choice":"keep","comments":[{"quote":"plan","text":"!echo reached"}]}"#,
        ),
        (
            &answer,
            r#"{"asked":1,"verdict":"change","text":"!echo reached"}"#,
        ),
    ] {
        assert_eq!(
            call_of_nobody(&board, &approver(), (route, body)).0,
            403,
            "{body}"
        );
    }
    assert!(!folder.read("log").contains("echo reached"));
    let keep = r#"{"choice":"keep","feedback":"look again"}"#;
    assert_eq!(call_of_nobody(&board, &operator(), (&plan, keep)).0, 200);
    waited(|| folder.read("log").contains("look again"));
    assert_eq!(call_of_nobody(&board, &operator(), (&plan, keep)).0, 500);
    let other = asking(&board, "Ship that");
    let accept = r#"{"choice":"accept"}"#;
    let route = format!("POST /api/cards/{other}/plan");
    assert_eq!(call_of_nobody(&board, &approver(), (&route, accept)).0, 200);
    let last = asking(&board, "Ship more");
    let dismiss = r#"{"choice":"dismiss"}"#;
    let route = format!("POST /api/cards/{last}/plan");
    assert_eq!(
        call_of_nobody(&board, &approver(), (&route, dismiss)).0,
        200
    );
    board.stop();
}

fn plan_of(card: &Value) -> Value {
    let plans = list(card, "items").iter();
    let mut plans = plans.filter(|item| text(item, "kind") == "plan");
    plans.next_back().unwrap().clone()
}

#[test]
fn an_operator_edits_the_plan_while_accepting_it_and_the_agent_gets_the_edited_one() {
    let Bench { folder, board } = bench("replan");
    let id = asking(&board, "Ship plansteps");
    let route = format!("POST /api/cards/{id}/plan");
    let (_, card) = call_of_nobody(&board, &operator(), (&route, r#"{"choice":"none"}"#));
    assert!(!text(&card, "error").is_empty());
    let shown = until(&board, &id, |card| text(card, "planState") == "pending");
    let plan = text(&plan_of(&shown), "id").to_string();
    let steps = r#"[{"from":2,"text":"Three"},{"text":"Four"}]"#;
    let body = |plan: &str| format!(r#"{{"choice":"accept","plan":"{plan}","steps":{steps}}}"#);
    assert_eq!(
        call_of_nobody(&board, &approver(), (&route, &body(&plan))).0,
        403
    );
    assert_eq!(
        call_of_nobody(&board, &operator(), (&route, &body("old"))).0,
        500
    );
    let none = format!(r#"{{"choice":"accept","plan":"{plan}","steps":[]}}"#);
    assert_eq!(call_of_nobody(&board, &operator(), (&route, &none)).0, 500);
    assert!(!folder.read("log").contains(r#""type":"review""#));
    let (status, card) = call_of_nobody(&board, &operator(), (&route, &body(&plan)));
    assert_eq!(status, 200);
    let edited = "# Refunds\n\n1. Three\n2. Four";
    assert_eq!(text(&card, "plan"), edited);
    assert_eq!(text(&card, "planState"), "accepted");
    let kept = plan_of(&card);
    assert_eq!(text(&kept, "plan"), edited);
    let outline = kept.get("outline").unwrap();
    assert_eq!(list(outline, "steps").len(), 2);
    let verdict = list(&card, "items")
        .iter()
        .find(|item| text(item, "kind") == "verdict")
        .unwrap();
    assert_eq!(verdict.get("edited"), Some(&Value::Bool(true)));
    assert_eq!(text(verdict.get("by").unwrap(), "id"), "olga");
    waited(|| folder.read("log").contains("2. Four"));
    let log = folder.read("log");
    assert!(
        log.contains(r##""verdict":"manual","plan":"# Refunds"##),
        "{log}"
    );
    assert!(log.contains("1. Three") && !log.contains("1. One"), "{log}");
    board.stop();
}

#[test]
fn comments_take_the_edited_steps_along_for_the_next_plan_to_start_from() {
    let Bench { folder, board } = bench("replan-comments");
    let id = asking(&board, "Ship plansteps");
    let route = format!("POST /api/cards/{id}/plan");
    let shown = until(&board, &id, |card| text(card, "planState") == "pending");
    let plan = text(&plan_of(&shown), "id").to_string();
    let body = |plan: &str, steps: &str| {
        format!(
            r#"{{"choice":"keep","feedback":"Be brief","comments":[{{"quote":"One","text":"Why?"}}],"plan":"{plan}","steps":{steps}}}"#
        )
    };
    let steps = r#"[{"from":2,"text":"Three"},{"text":"Four"}]"#;
    for refused in [body("old", steps), body(&plan, "[]")] {
        assert_eq!(
            call_of_nobody(&board, &operator(), (&route, &refused)).0,
            500
        );
    }
    assert!(!folder.read("log").contains(r#""type":"review""#));
    let sent = body(&plan, steps);
    assert_eq!(call_of_nobody(&board, &approver(), (&route, &sent)).0, 403);
    let (status, card) = call_of_nobody(&board, &operator(), (&route, &sent));
    assert_eq!(status, 200);
    assert_eq!(text(&card, "planState"), "none");
    assert_eq!(
        text(&plan_of(&card), "plan"),
        "# Refunds\n\n1. Three\n2. Four"
    );
    let verdict = list(&card, "items").last().unwrap();
    assert_eq!(verdict.get("edited"), Some(&Value::Bool(true)));
    assert_eq!(text(verdict, "said"), "Be brief");
    assert_eq!(list(verdict, "comments").len(), 1);
    waited(|| folder.read("log").contains("2. Four"));
    let log = folder.read("log");
    for told in [
        r#""verdict":"change""#,
        "Why?",
        "Be brief",
        "Start the next plan from the one below",
        "1. Three",
    ] {
        assert!(log.contains(told), "{told} in {log}");
    }
    board.stop();
}

#[test]
fn files_shown_for_approval_are_not_edited_as_a_plan() {
    let Bench { folder, board } = bench("replan-files");
    let id = asking(&board, "Set up planfiles");
    let shown = until(&board, &id, |card| text(card, "planState") == "pending");
    let plan = text(&plan_of(&shown), "id").to_string();
    let route = format!("POST /api/cards/{id}/plan");
    let body = format!(r#"{{"choice":"accept","plan":"{plan}","steps":[{{"text":"a"}}]}}"#);
    let (status, told) = call_of_nobody(&board, &operator(), (&route, &body));
    assert_eq!(status, 500);
    assert!(text(&told, "error").contains("approve whole"));
    assert_eq!(
        call_of_nobody(&board, &approver(), (&route, r#"{"choice":"accept"}"#)).0,
        200
    );
    assert!(!folder.read("log").contains(r#""plan":"#));
    board.stop();
}

#[test]
fn an_approver_approves_a_plan_but_only_an_operator_turns_on_auto_mode() {
    let Bench { folder, board } = bench("bypass");
    let id = asking(&board, "Ship it");
    let answer = format!("POST /api/cards/{id}/answer");
    let bypass = r#"{"asked":1,"verdict":"bypass"}"#;
    let (status, told) = call_of_nobody(&board, &approver(), (&answer, bypass));
    assert_eq!(status, 403);
    assert!(
        text(&told, "error").contains("operator"),
        "{}",
        told.to_json()
    );
    assert!(!folder.read("log").contains(r#""verdict":"bypass""#));
    let manual = r#"{"asked":1,"verdict":"manual"}"#;
    assert_eq!(
        call_of_nobody(&board, &approver(), (&answer, manual)).0,
        200
    );
    let other = asking(&board, "Ship that");
    let answer = format!("POST /api/cards/{other}/answer");
    assert_ne!(
        call_of_nobody(&board, &operator(), (&answer, bypass)).0,
        200
    );
    folder.write("home/config.json", r#"{"sandbox":"docker"}"#);
    assert_eq!(
        call_of_nobody(&board, &operator(), (&answer, bypass)).0,
        200
    );
    waited(|| folder.read("log").contains(r#""verdict":"bypass""#));
    board.stop();
}

#[test]
fn whoever_drives_moves_the_mode_of_a_task_while_it_works_and_free_only_in_a_sandbox() {
    let Bench { folder, board } = bench("moding");
    let id = asking(&board, "Ship it");
    let path = format!("PATCH /api/cards/{id}");
    let moved = |who: &Person, mode: &str| {
        let body = format!(r#"{{"buildMode":"{mode}"}}"#);
        call_of_nobody(&board, who, (&path, &body)).0
    };
    assert_eq!(moved(&approver(), "default"), 403);
    assert_eq!(moved(&operator(), "plan"), 400);
    assert_eq!(moved(&operator(), "bypass"), 409);
    assert_eq!(moved(&operator(), "default"), 200);
    let line = r#"{"type":"mode","mode":"#;
    assert!(!folder.read("log").contains(line));
    board.flow.store.change(&id, |card| {
        card.say("column", "working");
        card.say("planState", "accepted");
    });
    folder.write("home/config.json", r#"{"sandbox":"docker"}"#);
    assert_eq!(moved(&operator(), "bypass"), 200);
    waited(|| folder.read("log").contains(&format!(r#"{line}"bypass"}}"#)));
    let card = board.flow.card(&id).unwrap();
    assert_eq!(board.flow.mode(&card), "bypass");
    folder.write("home/config.json", "{}");
    assert_eq!(board.flow.mode(&card), "accept_edits");
    let acts = folder.read("acts");
    assert!(acts.contains(" mode mode=bypass"), "{acts}");
    assert!(acts.contains("mode refused mode=default"), "{acts}");
    board.stop();
}

#[test]
fn each_person_s_tasks_run_with_their_own_accounts_and_nobody_else_s() {
    let Bench { folder, board } = bench("accounts");
    let ana = person("ana", Role::Operator, true);
    let body = r#"{"title":"go on","start":true}"#;
    let (_, made) = call(&board, &ana, ("POST /api/cards", body));
    until(&board, text(&made, "id"), |card| {
        kinds(card).contains(&"result")
    });
    let given = folder.read("log.person");
    let lent = given.lines().last().unwrap().split_once('=').unwrap().1;
    let lent = parsed(lent);
    assert_eq!(lent.get("manages"), Some(&Value::Bool(false)));
    assert_eq!(lent.get("tools"), Some(&Value::Bool(false)));
    assert_eq!(lent.get("shared"), Some(&Value::Bool(true)));
    let at = text(&lent, "folder");
    assert!(at.contains("/home/accounts/") && !at.contains("ana"));
    waited(|| !board.console.models().is_empty());
    assert_eq!(folder.read("log.person").lines().count(), 1);
    board.stop();
}

#[test]
fn a_person_connects_an_account_in_a_console_only_they_hear() {
    let Bench { folder, board } = bench("mine");
    folder.write("home/config.json", r#"{"sandbox":"docker"}"#);
    let ana = person("ana", Role::Operator, true);
    let mut hers = board.listen(ana.clone(), "");
    let mut others = board.listen(person("bia", Role::Admin, false), "");
    let (status, _) = call(&board, &ana, ("POST /api/mine", r#"{"text":"hello"}"#));
    assert_eq!(status, 400);
    waited(|| call(&board, &ana, ("POST /api/mine", r#"{"text":"/connect a"}"#)).0 == 200);
    let linked = || {
        let (_, card) = call(&board, &ana, ("GET /api/mine", ""));
        let items = list(&card, "items").iter();
        let mut dialogs = items.filter_map(|item| item.get("dialog"));
        dialogs.any(|dialog| text(dialog, "url") == "https://a.test")
    };
    waited(linked);
    let reply = r#"{"asked":7,"value":"http://localhost/?code=SECRET"}"#;
    let (status, card) = call(&board, &ana, ("POST /api/mine/dialog", reply));
    assert!(status == 200 && !card.to_json().contains("SECRET"));
    let heard = |stream: &mut crate::Stream| {
        let mut all = String::new();
        while let Heard::Said(text) = stream.next(Duration::from_millis(200)) {
            all.push_str(&text);
        }
        all
    };
    assert!(heard(&mut hers).contains(r#""mine""#));
    assert!(!heard(&mut others).contains(r#""mine""#));
    board.stop();
}

#[test]
fn only_an_administrator_says_what_people_may_do() {
    let Bench {
        folder: _folder,
        board,
    } = bench("permissions");
    let ana = person("ana", Role::Operator, false);
    let change = ("PUT /api/permissions", r#"{"shared":false}"#);
    assert_eq!(call(&board, &ana, change).0, 403);
    let (status, told) = call(&board, &admin(), change);
    assert_eq!(status, 200);
    assert_eq!(told.get("shared"), Some(&Value::Bool(false)));
    waited(|| !board.console.models().is_empty());
    let (_, state) = call(&board, &ana, ("GET /api/state", ""));
    let allowed = state.get("allowed").unwrap();
    assert_eq!(allowed.get("shared"), Some(&Value::Bool(false)));
    assert!(!list(&state, "models").is_empty());
    for line in [
        "GET /api/accounts?of=server",
        "GET /api/accounts?of=server&listed=1",
    ] {
        assert_eq!(call(&board, &ana, (line, "")).0, 403, "{line}");
    }
    board.stop();
}

#[test]
fn only_an_administrator_adds_changes_or_removes_a_project_and_everyone_reads_what_they_may() {
    let Bench { folder, board } = bench("own-projects");
    let ana = person("ana", Role::Operator, false);
    let home = folder.0.join("home");
    let shelf = crate::hub::shelf(&home, &crate::owners::Owner::from(&ana));
    repository(&shelf.join("acme/shop"));
    let hers = format!(
        r#"{{"name":"Shop","folders":["{}"]}}"#,
        shelf.join("acme/shop").display()
    );
    let add = |who: &Person| call(&board, who, ("POST /api/projects", &hers));
    assert_eq!(add(&ana).0, 403);
    assert_eq!(call(&board, &ana, ("GET /api/github/repos", "")).0, 403);
    let clone = ("POST /api/github/clone", r#"{"repo":"acme/shop"}"#);
    assert_eq!(call(&board, &ana, clone).0, 403);
    let (status, made) = add(&admin());
    assert_eq!(status, 200, "{}", made.to_json());
    let address = |method: &str| format!("{method} /api/projects/{}", text(&made, "id"));
    let renamed = (address("PUT"), r#"{"name":"Mine"}"#);
    assert_eq!(call(&board, &ana, (&renamed.0, renamed.1)).0, 403);
    assert_eq!(call(&board, &ana, (&address("DELETE"), "")).0, 403);
    let (_, state) = call(&board, &ana, ("GET /api/state", ""));
    assert_eq!(list(&state, "projects").len(), 1);
    let task = format!(r#"{{"title":"x","project":"{}"}}"#, text(&made, "id"));
    assert_eq!(call(&board, &ana, ("POST /api/cards", &task)).0, 200);
    assert_eq!(call(&board, &admin(), (&address("DELETE"), "")).0, 400);
    board.stop();
}

#[test]
fn each_person_imports_issues_with_their_own_account_into_tasks_of_their_own() {
    let folder = Scratch::new("issues");
    let http = Arc::new(ScriptedHttp::default());
    let board = opened_with(&folder, http.clone());
    folder.write("home/config.json", r#"{"sandbox":"docker"}"#);
    let people = ["ana", "bia"].map(|name| person(name, Role::Operator, true));
    let sync = ("POST /api/jira/sync", "");
    assert_eq!(call(&board, &people[0], sync).0, 500);
    for who in &people {
        let home = folder.0.join("home");
        let at = crate::owners::Owner::from(who).folder(&home);
        let at = at.strip_prefix(&folder.0).unwrap().to_string_lossy();
        let entry = r#"{"connectors":[{"name":"jira","url":"https://jira.test","user":"U","token":"T","auth":"kept"}]}"#;
        folder.write(&format!("{at}/config.json"), entry);
        let grants = format!(r#"{{"jira":{{"U":"{0}@test","T":"{0}"}}}}"#, who.id);
        folder.write(&format!("{at}/grants.json"), &grants);
    }
    let found =
        r#"{"issues":[{"key":"A-1","self":"https://jira.test/x","fields":{"summary":"Ship"}}]}"#;
    for (who, added) in [(0, 1.0), (1, 1.0), (0, 0.0)] {
        if http.calls.lock().unwrap().len() < 4 {
            http.says(200, "{}", &[]);
        }
        http.says(200, found, &[]);
        http.says(200, found, &[]);
        let (status, told) = call(&board, &people[who], sync);
        assert_eq!(status, 200, "{}", told.to_json());
        assert_eq!(told.get("added"), Some(&Value::Number(added)));
        while http.get("https://drained", &[]).is_ok() {}
    }
    for who in &people {
        let (_, state) = call(&board, who, ("GET /api/state", ""));
        let cards = list(&state, "cards");
        assert_eq!(cards.len(), 1);
        assert_eq!(text(cards[0].get("owner").unwrap(), "id"), who.id);
    }
    let sent = http.calls.lock().unwrap();
    let used = |user: &str| {
        let key = format!("Basic {}", encoding::base64::encode(user.as_bytes()));
        let held = |sent: &&testkit::Sent| sent.1.iter().any(|(_, value)| *value == key);
        sent.iter().filter(held).count()
    };
    assert!(used("ana@test:ana") >= 2 && used("bia@test:bia") >= 2);
    drop(sent);
    board.stop();
}

#[test]
fn an_image_reaches_the_agent_and_only_who_sees_the_task_sees_it() {
    let Bench { folder, board } = bench("pictures");
    let ana = person("ana", Role::Operator, true);
    let png = encoding::base64::encode(b"\x89PNG\r\n\x1a\nrest");
    let body = format!(r#"{{"title":"go on","images":["{png}"],"start":true}}"#);
    let (status, made) = call(&board, &ana, ("POST /api/cards", &body));
    assert_eq!(status, 200, "{}", made.to_json());
    let id = text(&made, "id");
    until(&board, id, |card| kinds(card).contains(&"result"));
    let sent = format!(r#""images":[{{"type":"image/png","data":"{png}"}}]"#);
    assert_eq!(folder.read("log").matches(&sent).count(), 1);
    let say = format!("POST /api/cards/{id}/message");
    let wrong = r#"{"text":"see","images":["PHN2Zz4="]}"#;
    assert_eq!(call(&board, &ana, (&say, wrong)).0, 400);
    let alone = format!(r#"{{"text":"","images":["{png}"]}}"#);
    assert_eq!(call(&board, &ana, (&say, &alone)).0, 200);
    waited(|| folder.read("log").matches(&sent).count() == 2);
    assert!(folder.read("log").contains("Look at the attached image."));
    let name = list(&made, "images")[0].as_str().unwrap().to_string();
    let look = |who: &Person, name: &str| {
        let asked = Asked {
            method: "GET",
            path: &format!("/api/cards/{id}/image"),
            query: &format!("name={name}"),
            body: b"",
        };
        let reply = board.answer(&asked, who);
        (reply.status, reply.kind)
    };
    assert_eq!(look(&ana, &name), (200, "image/png"));
    assert_eq!(look(&person("bia", Role::Operator, true), &name).0, 404);
    assert_eq!(look(&ana, "..%2F..%2Fcards.json").0, 404);
    board.stop();
}

fn owner_id(card: &Value) -> &str {
    card.get("owner").map_or("", |owner| text(owner, "id"))
}

#[test]
fn only_who_created_a_task_changes_it_and_everyone_else_still_reads_it() {
    let bench = bench("owned");
    let (board, folder) = (&bench.board, &bench.folder);
    let bia = person("bia", Role::Operator, false);
    let (_, made) = call(board, &bia, ("POST /api/cards", r#"{"title":"Ship"}"#));
    let id = text(&made, "id").to_string();
    for (line, body) in [
        ("PATCH", r#"{"priority":"high"}"#),
        ("PATCH", r#"{"taskType":"bug"}"#),
        ("DELETE", ""),
        ("POST /start", ""),
        ("POST /stop", ""),
        ("POST /message", r#"{"text":"hi"}"#),
        ("POST /plan", r#"{"choice":"accept"}"#),
        ("POST /answer", r#"{"asked":1,"choice":"yes"}"#),
        ("POST /move", r#"{"column":"done"}"#),
        ("POST /deliver", ""),
        ("POST /merge", ""),
        ("POST /reviewed", r#"{"on":true}"#),
        ("POST /comments", r#"{"text":"hi"}"#),
        ("PUT /brief", r#"{"problem":"x","criteria":[]}"#),
        ("DELETE /job", r#"{"job":"bg_1"}"#),
    ] {
        let (method, action) = line.split_once(' ').unwrap_or((line, ""));
        let line = format!("{method} /api/cards/{id}{action}?language=pt");
        for who in [admin(), operator()] {
            let (status, told) = call(board, &who, (&line, body));
            assert_eq!(status, 403, "{line} {}", told.to_json());
        }
    }
    let card = until(board, &id, |card| !text(card, "priority").is_empty());
    assert_eq!(
        (owner_id(&card), text(&card, "priority")),
        ("bia", "medium")
    );
    assert_eq!(text(&card, "language"), text(&made, "language"));
    let diff = format!("GET /api/cards/{id}/diff");
    assert_eq!(call(board, &admin(), (&diff, "")).0, 200);
    let path = format!("PATCH /api/cards/{id}");
    let (status, card) = call(board, &bia, (&path, r#"{"priority":"high"}"#));
    assert_eq!((status, text(&card, "priority")), (200, "high"));
    assert_eq!(call(board, &bia, (&path, r#"{"priority":"soon"}"#)).0, 400);
    let (status, card) = call(board, &bia, (&path, r#"{"taskType":"bug"}"#));
    assert_eq!((status, text(&card, "taskType")), (200, "bug"));
    assert_eq!(text(&card, "taskTypeBy"), "hand");
    assert_eq!(call(board, &bia, (&path, r#"{"taskType":"epic"}"#)).0, 400);
    let acts = folder.read("acts");
    assert!(acts.contains("ana task change refused"), "{acts}");
    assert!(
        acts.contains(&format!(
            "bia task change changed=priority priority=high task={id}"
        )),
        "{acts}"
    );
    let typed = format!("bia task change changed=taskType taskType=bug task={id}");
    assert!(acts.contains(&typed), "{acts}");
    board.stop();
}

#[test]
fn an_administrator_takes_over_another_person_s_task_and_nobody_else_does() {
    let bench = bench("taken");
    let (board, folder) = (&bench.board, &bench.folder);
    let bia = person("bia", Role::Operator, false);
    let (_, made) = call(board, &bia, ("POST /api/cards", r#"{"title":"Ship"}"#));
    let id = text(&made, "id").to_string();
    let take = format!("POST /api/cards/{id}/owner");
    let change = format!("PATCH /api/cards/{id}");
    let high = r#"{"priority":"high"}"#;
    assert_eq!(call(board, &operator(), (&take, "")).0, 403);
    assert_eq!(call(board, &admin(), (&change, high)).0, 403);
    let (status, card) = call(board, &admin(), (&take, ""));
    assert_eq!((status, owner_id(&card)), (200, "ana"));
    assert_eq!(call(board, &admin(), (&change, high)).0, 200);
    assert_eq!(call(board, &bia, (&change, high)).0, 403);
    let gone = "POST /api/cards/00000000-0000-4000-8000-00000000dead/owner";
    assert_eq!(call(board, &admin(), (gone, "")).0, 404);
    let acts = folder.read("acts");
    assert!(
        acts.contains(&format!("ana task take over task={id}")),
        "{acts}"
    );
    board.stop();
}

#[test]
fn a_task_of_nobody_goes_to_who_acts_first_and_one_left_behind_only_to_an_administrator() {
    let Bench {
        folder: _kept,
        board,
    } = bench("taken");
    let bia = person("bia", Role::Operator, false);
    let (_, made) = call(&board, &bia, ("POST /api/cards", r#"{"title":"Ship"}"#));
    let id = text(&made, "id").to_string();
    let path = format!("PATCH /api/cards/{id}");
    let change = |who: &Person| call(&board, who, (&path, r#"{"priority":"low"}"#));
    assert_eq!(change(&admin()).0, 403);
    board.people.admit("bia", false).unwrap();
    board
        .flow
        .store
        .edit(&id, |card| assert_eq!(owner_id(&card.0), "bia"));
    assert_eq!(change(&operator()).0, 403);
    let (status, card) = change(&admin());
    assert_eq!((status, owner_id(&card)), (200, "ana"));
    board.people.admit("bia", true).unwrap();
    assert_eq!(change(&bia).0, 403);
    board
        .flow
        .store
        .edit(&id, |card| card.set("owner", Value::Null));
    let (status, card) = change(&bia);
    assert_eq!((status, owner_id(&card)), (200, "bia"));
    assert_eq!(change(&admin()).0, 403);
    board.stop();
}

#[test]
fn the_people_offered_are_those_who_may_sign_in_and_a_private_person_sees_only_themselves() {
    let Bench {
        folder: _kept,
        board,
    } = bench("people");
    call(&board, &admin(), ("POST /api/cards", r#"{"title":"Ship"}"#));
    call(
        &board,
        &person("bia", Role::Viewer, false),
        ("GET /api/state", ""),
    );
    let ids = |who: &Person| {
        let (_, state) = call(&board, who, ("GET /api/state", ""));
        let people = list(&state, "people").iter();
        people
            .map(|known| text(known, "id").to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&operator()), ["ana", "bia"]);
    board.people.admit("bia", false).unwrap();
    assert_eq!(ids(&operator()), ["ana"]);
    let carla = person("carla", Role::Operator, true);
    assert_eq!(ids(&carla), ["carla"]);
    board.stop();
}

#[test]
fn an_imported_issue_brings_its_priority_and_its_type_until_someone_changes_them_by_hand() {
    let folder = Scratch::new("tracked");
    let http = Arc::new(ScriptedHttp::default());
    let board = opened_with(&folder, http.clone());
    folder.write("home/config.json", r#"{"sandbox":"docker"}"#);
    let ana = person("ana", Role::Operator, true);
    let at = crate::owners::Owner::from(&ana).folder(&folder.0.join("home"));
    let at = at
        .strip_prefix(&folder.0)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let entry = r#"{"connectors":[{"name":"jira","url":"https://jira.test","user":"U","token":"T","auth":"kept"}]}"#;
    folder.write(&format!("{at}/config.json"), entry);
    folder.write(
        &format!("{at}/grants.json"),
        r#"{"jira":{"U":"ana@test","T":"ana"}}"#,
    );
    let issue = |priority: &str, sort: &str| {
        format!(
            r#"{{"issues":[{{"key":"A-1","self":"https://jira.test/x","fields":{{"summary":"Ship","priority":{{"name":"{priority}"}},"issuetype":{{"name":"{sort}"}}}}}}]}}"#
        )
    };
    let sync = |found: String| {
        http.says(200, "{}", &[]);
        http.says(200, &found, &[]);
        let (status, told) = call(&board, &ana, ("POST /api/jira/sync", ""));
        assert_eq!(status, 200, "{}", told.to_json());
        let (_, state) = call(&board, &ana, ("GET /api/state", ""));
        list(&state, "cards")[0].clone()
    };
    let card = sync(issue("High", "Bug"));
    assert_eq!(
        (text(&card, "priority"), text(&card, "priorityBy")),
        ("high", "issue")
    );
    let typed = |card: &Value| ["taskType", "taskTypeBy"].map(|name| text(card, name).to_string());
    assert_eq!(typed(&card), ["bug", "issue"]);
    let path = format!("PATCH /api/cards/{}", text(&card, "id"));
    call(&board, &ana, (&path, r#"{"priority":"urgent"}"#));
    let card = sync(issue("Lowest", "História"));
    assert_eq!(text(&card, "priority"), "urgent");
    assert_eq!(typed(&card), ["feature", "issue"]);
    call(&board, &ana, (&path, r#"{"taskType":"task"}"#));
    assert_eq!(typed(&sync(issue("Lowest", "Bug"))), ["task", "hand"]);
    board.stop();
}

#[test]
fn only_an_administrator_manages_people_and_each_change_is_noted() {
    let Bench { folder, board } = bench("people");
    let bia = person("bia", Role::Operator, false);
    assert_eq!(call(&board, &bia, ("GET /api/people", "")).0, 403);
    let demote = ("PUT /api/people", r#"{"name":"bia","role":"approver"}"#);
    assert_eq!(call(&board, &bia, demote).0, 403);
    let (status, told) = call(&board, &admin(), demote);
    assert_eq!(status, 200);
    assert_eq!(text(&list(&told, "people")[1], "role"), "approver");
    let off = ("PUT /api/people", r#"{"name":"bia","active":false}"#);
    assert_eq!(call(&board, &admin(), off).0, 200);
    let own = ("PUT /api/people", r#"{"name":"ana","active":false}"#);
    assert_eq!(call(&board, &admin(), own).0, 403);
    let invite = ("POST /api/people", r#"{"name":"cid","role":"viewer"}"#);
    let (status, made) = call(&board, &admin(), invite);
    assert_eq!((status, text(&made, "name")), (200, "cid"));
    let acts = folder.read("acts");
    for line in [
        "bia look",
        "ana access role person=bia as=approver",
        "ana access off person=bia",
        "ana access off refused person=ana",
        "ana access add person=cid as=viewer",
    ] {
        assert!(acts.contains(line), "{line}\n{acts}");
    }
    assert!(!acts.contains(text(&made, "key")));
    board.stop();
}

#[test]
fn a_company_account_without_access_leaves_the_people_and_loses_its_say_over_tasks() {
    let Bench {
        folder: _kept,
        board,
    } = bench("barred");
    let cid = person("sso:x1", Role::Operator, false);
    assert_eq!(call(&board, &cid, ("GET /api/state", "")).0, 200);
    let names = || {
        let (_, state) = call(&board, &admin(), ("GET /api/state", ""));
        let people = list(&state, "people").iter();
        people
            .map(|each| text(each, "id").to_string())
            .collect::<Vec<_>>()
    };
    let role = || board.flow.role_now(("sso:x1", Role::Operator));
    assert!(names().contains(&"sso:x1".to_string()));
    assert_eq!(role(), Some(Role::Operator));
    let off = ("PUT /api/people", r#"{"name":"sso:x1","active":false}"#);
    assert_eq!(call(&board, &admin(), off).0, 200);
    assert!(!names().contains(&"sso:x1".to_string()));
    assert_eq!(role(), None);
    board.stop();
}

fn told_early(board: &Arc<Board>, id: &str, clusters: &[Value]) {
    let early = |who: &Person| call(board, who, (&format!("GET /api/cards/{id}/map"), ""));
    assert_eq!(early(&person("bia", Role::Viewer, true)).0, 404);
    let (_, soon) = early(&admin());
    assert_eq!(list(soon.get("map").unwrap(), "clusters"), clusters);
}

fn maps_again(board: &Arc<Board>, id: &str) {
    let store = &board.flow.store;
    let kept = || store.get(id).unwrap().0.get("review").cloned();
    store.change(id, |card| card.set("review", Value::Null));
    until(board, id, |card| text(card, "state") == "idle");
    let route = format!("GET /api/cards/{id}/diff");
    let (_, again) = call(board, &admin(), (&route, ""));
    assert_eq!(list(again.get("map").unwrap(), "clusters").len(), 2);
    let first = kept();
    assert!(first.as_ref().is_some_and(|kept| *kept != Value::Null));
    call(board, &admin(), (&route, ""));
    assert_eq!(kept(), first);
    told_early(board, id, &list(again.get("map").unwrap(), "clusters")[..1]);
}

#[test]
fn a_review_map_the_agent_records_reaches_whoever_sees_the_task_with_its_captures() {
    let Bench { folder, board } = bench("mapped");
    let ana = person("ana", Role::Operator, true);
    let body = r#"{"title":"go on","start":true}"#;
    let (_, made) = call(&board, &ana, ("POST /api/cards", body));
    let id = text(&made, "id").to_string();
    until(&board, &id, |card| kinds(card).contains(&"result"));
    let root = text(&until(&board, &id, |_| true), "worktree").to_string();
    let base = folder.0.join("base");
    fs::create_dir_all(&base).unwrap();
    for line in [
        &["git", "init", "-q", "-b", "main"][..],
        &["git", "commit", "-q", "--allow-empty", "-m", "start"],
        &["git", "worktree", "add", "-q", "-b", "mapped", &root],
    ] {
        let ran = crate::testing::programs().run(line, &base);
        assert!(ran.ok, "{}", ran.err);
    }
    board.flow.store.change(&id, |card| {
        let tree = format!(r#"[{{"name":"","path":"{root}","base":"","pull":null}}]"#);
        card.set("trees", parsed(&tree));
    });
    let say = format!("POST /api/cards/{id}/message");
    assert_eq!(call(&board, &ana, (&say, r#"{"text":"mapped"}"#)).0, 200);
    waited(|| folder.read("log").contains("mapped"));
    let looked = |who: &Person| call(&board, who, (&format!("GET /api/cards/{id}/diff"), ""));
    waited(|| {
        looked(&ana)
            .1
            .get("map")
            .is_some_and(|map| *map != Value::Null)
    });
    let (_, seen) = looked(&ana);
    let clusters = list(seen.get("map").unwrap(), "clusters");
    let files = |at: usize| list(&clusters[at], "files").to_vec();
    assert_eq!(files(0), [Value::String("a.ts".into())]);
    assert_eq!(files(1), [Value::String("b.ts".into())]);
    let card = until(&board, &id, |card| kinds(card).contains(&"note"));
    assert!(card.to_json().contains("gone.ts, which is not among"));
    maps_again(&board, &id);
    let (_, seen) = looked(&ana);
    let clusters = list(seen.get("map").unwrap(), "clusters");
    let picture = text(&list(&clusters[0], "captures")[0], "after").to_string();
    let image = |who: &Person| {
        let asked = Asked {
            method: "GET",
            path: &format!("/api/cards/{id}/image"),
            query: &format!("name={picture}"),
            body: b"",
        };
        board.answer(&asked, who).status
    };
    assert_eq!(image(&ana), 200);
    let other = person("bia", Role::Viewer, true);
    assert_eq!((image(&other), looked(&other).0), (404, 404));
    assert_eq!(looked(&person("bia", Role::Viewer, false)).0, 200);
    fs::write(format!("{root}/a.ts"), "changed\n").unwrap();
    let (_, later) = looked(&ana);
    let stale = list(&list(later.get("map").unwrap(), "clusters")[0], "stale").to_vec();
    assert_eq!(stale, [Value::String("a.ts".into())]);
    board.stop();
}

#[test]
fn whoever_drives_a_task_writes_its_brief_and_it_is_noted_without_its_words() {
    let bench = bench("brief");
    let (board, folder) = (&bench.board, &bench.folder);
    let (_, made) = call(board, &admin(), ("POST /api/cards", r#"{"title":"Cart"}"#));
    let id = text(&made, "id").to_string();
    let path = format!("PUT /api/cards/{id}/brief");
    let body =
        r#"{"problem":"Carts look blank","criteria":[{"text":"Says it is empty","done":false}]}"#;
    assert_eq!(call_of_nobody(board, &approver(), (&path, body)).0, 403);
    assert_eq!(
        call_of_nobody(board, &operator(), (&path, r#"{"problem":3}"#)).0,
        400
    );
    let (status, card) = call_of_nobody(board, &operator(), (&path, body));
    assert_eq!(status, 200, "{}", card.to_json());
    assert_eq!(text(&card, "briefBy"), "hand");
    let brief = card.get("brief").unwrap();
    assert_eq!(text(brief, "problem"), "Carts look blank");
    assert_eq!(
        text(&list(brief, "criteria")[0], "text"),
        "Says it is empty"
    );
    let acts = folder.read("acts");
    assert!(
        acts.contains(&format!("olga task brief task={id}")),
        "{acts}"
    );
    assert!(acts.contains("ivo task brief refused") && acts.contains("olga task brief failed"));
    assert!(!acts.contains("Carts look blank"));
    board.stop();
}

#[test]
fn the_page_is_offered_no_local_nor_automatic_model_and_a_task_is_not_set_to_one() {
    let Bench { folder, board } = bench("local-models");
    let kept = r#"{"model":"a:one","small_model":"local:gemma-4","execute_model":"b:two"}"#;
    folder.write("home/config.json", kept);
    waited(|| board.console.models() == ["a:one", "b:two"]);
    let (_, state) = call(&board, &admin(), ("GET /api/state", ""));
    let offered: Vec<&str> = list(&state, "models")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(offered.contains(&"b:two") && !offered.contains(&"local:gemma-4"));
    for model in ["local:gemma-4", "kiro:auto"] {
        assert!(!crate::console::offered(model), "{model}");
        assert!(board.chosen_model(model).is_err(), "{model}");
    }
    assert!(crate::console::offered("kiro:auto-1"));
    board.stop();
}

#[test]
fn a_task_written_as_one_long_paragraph_reaches_the_card_and_the_agent_whole() {
    let bench = bench("whole");
    let (folder, board) = (&bench.folder, &bench.board);
    let asked = format!(
        "{}and the last word is xylophone",
        "keep the filters ".repeat(9_000)
    );
    let body = format!(r#"{{"title":"{asked}","description":"","start":true}}"#);
    let (status, card) = call(board, &admin(), ("POST /api/cards", &body));
    assert_eq!(status, 200);
    assert_eq!(text(&card, "description"), asked);
    assert!(text(&card, "title").chars().count() <= 60);
    assert!(text(&card, "title").ends_with('…'));
    waited(|| {
        folder
            .read("log")
            .contains("and the last word is xylophone")
    });
}

#[test]
fn words_too_long_for_a_message_or_a_title_are_refused_and_nothing_is_cut() {
    let bench = bench("refused");
    let board = &bench.board;
    let id = asking(board, "perm");
    let long = "a".repeat(20_001);
    let line = format!("POST /api/cards/{id}/message");
    let (status, told) = call(board, &admin(), (&line, &format!(r#"{{"text":"{long}"}}"#)));
    assert_eq!(status, 400);
    assert!(text(&told, "error").contains("20000 characters"));
    let line = format!("PATCH /api/cards/{id}");
    let (status, _) = call(
        board,
        &admin(),
        (&line, &format!(r#"{{"title":"{long}"}}"#)),
    );
    assert_eq!(status, 400);
}

#[test]
fn no_pull_request_is_opened_while_the_agent_works_or_waits_for_an_answer() {
    let bench = bench("busy");
    let (board, log) = (&bench.board, || bench.folder.read("log"));
    let id = started(&bench.folder, board);
    until(board, &id, |card| text(card, "state") == "waiting");
    let line = format!("POST /api/cards/{id}/deliver");
    let (status, told) = call(board, &admin(), (&line, "{}"));
    assert_eq!(status, 409);
    assert!(text(&told, "error").contains("waiting for an answer"));
    board
        .flow
        .store
        .change(&id, |card| card.say("state", "running"));
    let (status, told) = call(board, &admin(), (&line, "{}"));
    assert_eq!(status, 409);
    assert!(text(&told, "error").contains("still working"));
    assert!(!log().contains("gh pr create"));
    board.flow.store.change(&id, |card| {
        card.say("state", "idle");
        card.say("titleBy", "request");
    });
    let tree = bench.folder.0.join("home/board/tasks");
    let found = crate::testing::programs().run(&["find", ".", "-name", "a.ts"], &tree);
    fs::write(tree.join(found.out.trim()), "two\n").unwrap();
    assert_eq!(call(board, &admin(), (&line, "{}")).0, 200);
    assert!(
        log().contains("--title Ship it --body-file -\n<details>"),
        "{}",
        log()
    );
}

fn alive(board: &Board, id: &str) -> Option<u32> {
    board.flow.runner.live().get(id).map(|live| live.pid)
}

fn breathes(pid: u32) -> bool {
    let asked = ["kill", "-0", &pid.to_string()];
    let found = crate::testing::programs().run(&asked, std::path::Path::new("/"));
    found.ok
}

#[test]
fn a_task_is_not_closed_under_its_agent_until_somebody_stops_it_on_purpose() {
    let bench = bench("closing");
    let (board, folder) = (&bench.board, &bench.folder);
    let waiting = asking(board, "perm");
    let (_, made) = call(
        board,
        &admin(),
        ("POST /api/cards", r#"{"title":"zzz","start":true}"#),
    );
    let running = text(&made, "id").to_string();
    until(board, &running, |card| kinds(card).contains(&"text"));
    for (id, why) in [
        (&waiting, "waiting for an answer"),
        (&running, "still working"),
    ] {
        let line = |verb: &str| format!("{verb} /api/cards/{id}");
        for (address, body) in [
            (format!("{}/move", line("POST")), r#"{"column":"done"}"#),
            (format!("{}/move", line("POST")), r#"{"column":"backlog"}"#),
            (format!("{}/merge", line("POST")), r#"{"method":"merge"}"#),
            (line("DELETE"), "{}"),
        ] {
            let (status, told) = call(board, &admin(), (&address, body));
            assert_eq!(status, 409, "{address}");
            assert!(text(&told, "error").contains(why), "{}", told.to_json());
        }
        let pid = alive(board, id).unwrap();
        assert!(breathes(pid));
        let stopped = r#"{"column":"done","stop":true}"#;
        let (status, card) = call(
            board,
            &admin(),
            (&format!("{}/move", line("POST")), stopped),
        );
        assert_eq!((status, text(&card, "column")), (200, "done"));
        assert_eq!(text(&card, "state"), "idle");
        assert!(!breathes(pid) && alive(board, id).is_none());
        assert!(
            folder
                .read("acts")
                .contains(&format!("ana cancel task={id}"))
        );
        assert_eq!(call(board, &admin(), (&line("DELETE"), "{}")).0, 200);
    }
}

#[test]
fn a_task_deleted_on_purpose_ends_its_agent_before_its_folder_goes() {
    let bench = bench("deleting");
    let board = &bench.board;
    let id = started(&bench.folder, board);
    let card = until(board, &id, |card| text(card, "state") == "waiting");
    let pid = alive(board, &id).unwrap();
    let line = format!("DELETE /api/cards/{id}");
    assert_eq!(call(board, &admin(), (&line, "")).0, 409);
    assert!(std::path::Path::new(text(&card, "worktree")).exists());
    assert_eq!(call(board, &admin(), (&line, r#"{"stop":true}"#)).0, 200);
    assert!(!breathes(pid));
    assert!(!std::path::Path::new(text(&card, "worktree")).exists());
}

#[test]
fn a_merge_made_after_the_task_was_shipped_by_hand_is_noticed() {
    let bench = bench("shipped-first");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    finishes(board, &id);
    board.flow.move_to(&id, "done").unwrap();
    board.flow.delivery.refresh(&board.flow);
    let card = board.flow.card(&id).unwrap();
    assert_eq!(text(card.0.get("pull").unwrap(), "state"), "OPEN");
    assert!(std::path::Path::new(card.text("worktree")).exists());
    folder.write("log.state", "MERGED");
    board.flow.delivery.refresh(&board.flow);
    let card = until(board, &id, |card| {
        !std::path::Path::new(text(card, "worktree")).exists()
    });
    assert_eq!(text(card.get("pull").unwrap(), "state"), "MERGED");
    assert_eq!(text(&card, "column"), "done");
    let merged = |item: &&Value| text(item, "event") == "merged";
    assert_eq!(list(&card, "items").iter().filter(merged).count(), 1);
}

#[test]
fn a_merge_made_on_github_waits_for_the_agent_before_the_folder_goes() {
    let bench = bench("merged-there");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    finishes(board, &id);
    folder.write("log.state", "MERGED");
    let look = |state: &str| {
        board
            .flow
            .store
            .change(&id, |card| card.say("state", state));
        board.flow.delivery.refresh(&board.flow);
        board.flow.card(&id).unwrap()
    };
    for state in ["running", "waiting"] {
        let card = look(state);
        assert!(card.is("column", "review") && card.is("state", state));
        assert_eq!(text(card.0.get("pull").unwrap(), "state"), "MERGED");
        assert!(std::path::Path::new(card.text("worktree")).exists());
    }
    let events = |card: &crate::card::Card| {
        let merged = |item: &&Value| text(item, "event") == "merged";
        card.items().iter().filter(merged).count()
    };
    let card = look("idle");
    assert!(card.is("column", "done"));
    assert_eq!(events(&card), 1);
    assert!(!std::path::Path::new(card.text("worktree")).exists());
}

fn delivered(folder: &Scratch, board: &Board) -> String {
    let id = built(folder, board);
    finishes(board, &id);
    board.flow.runner.halt(&id);
    board.flow.store.change(&id, |card| {
        card.say("state", "failed");
        card.say("session", "");
        let mut trees = crate::tasks::trees_of(card);
        let mut pull = trees[0].get("pull").unwrap().clone();
        crate::value::set(&mut pull, "mergeable", crate::value::string("CONFLICTING"));
        crate::value::set(&mut trees[0], "pull", pull);
        card.set("trees", Value::Array(trees));
    });
    folder.write("log", "");
    id
}

fn caught(folder: &Scratch, board: Arc<Board>, change: impl Fn(&mut crate::card::Card)) -> String {
    let id = built(folder, &board);
    board.flow.store.change(&id, |card| {
        let mut trees = crate::tasks::trees_of(card);
        crate::value::set(&mut trees[0], "pull", Value::Null);
        card.set("trees", Value::Array(trees));
        card.set("gate", Value::Null);
        card.set("added", crate::value::figure(0));
        card.set("removed", crate::value::figure(0));
        card.say("column", "working");
        change(card);
    });
    board.stop();
    folder.write("log", "");
    id
}

fn openings(card: &Value) -> usize {
    let items = list(card, "items").iter();
    items.filter(|item| text(item, "event") == "opened").count()
}

fn creations(folder: &Scratch) -> usize {
    folder.read("log").matches("gh pr create").count()
}

#[test]
fn a_server_stopped_right_after_a_turn_begins_the_review_when_it_starts_again_and_opens_nothing() {
    let Bench { folder, board } = bench("owed");
    let id = caught(&folder, board, |card| {
        let ended = crate::runner::Ended {
            ok: true,
            ..Default::default()
        };
        crate::due::owe(card, &ended);
    });
    let board = opened(&folder);
    in_review(&board, &id);
    let card = board.flow.card(&id).unwrap();
    assert!(crate::concluding::reviews(&card) && !crate::owing::owing(&card));
    assert_eq!((openings(&card.0), creations(&folder)), (0, 0));
    assert!(!remote(&folder));
}

#[test]
fn a_server_stopped_as_the_review_ended_opens_the_pull_request_once_when_it_starts_again() {
    let Bench { folder, board } = bench("concluded");
    let id = built(&folder, &board);
    let print = told(&board, &id, "print");
    board.flow.store.change(&id, |card| {
        crate::reviewing::tell(card, "done", &print);
        assert!(crate::concluding::concluded(card).is_some());
        assert!(crate::concluding::concluded(card).is_none());
    });
    board.stop();
    let board = opened(&folder);
    waited(|| board.working() == 0);
    let card = board.flow.card(&id).unwrap();
    assert_eq!(text(card.0.get("pull").unwrap(), "url"), "https://g/1");
    assert_eq!((openings(&card.0), creations(&folder)), (1, 1));
    board.stop();
    let board = opened(&folder);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!((board.working(), creations(&folder)), (0, 1));
}

fn steps(stream: &mut crate::stream::Stream) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    while let Heard::Said(event) = stream.next(Duration::from_millis(200)) {
        let Some(event) = event.strip_prefix("data: ") else {
            continue;
        };
        let event = json::parse(event.trim()).unwrap();
        let step = event.get("gate").map_or("", |gate| text(gate, "step"));
        if !step.is_empty() && seen.last().is_none_or(|last| last != step) {
            seen.push(step.to_string());
        }
    }
    seen
}

#[test]
fn opening_a_pull_request_tells_each_step_as_it_begins() {
    let Bench { folder, board } = bench("steps");
    let id = built(&folder, &board);
    let tree = PathBuf::from(board.flow.card(&id).unwrap().text("worktree")).join("api");
    fs::write(tree.join("late.ts"), "late\n").unwrap();
    board.flow.store.change(&id, |card| {
        crate::reviewing::tell(card, "print", "");
    });
    let mut stream = board.listen(admin(), "");
    let line = format!("POST /api/cards/{id}/deliver");
    assert_eq!(call(&board, &admin(), (&line, "{}")).0, 200);
    assert_eq!(steps(&mut stream), ["commit", "push", "create"]);
}

#[test]
fn a_server_stopped_while_opening_a_pull_request_shows_no_step_under_way() {
    let Bench { folder, board } = bench("half");
    let id = built(&folder, &board);
    board.flow.store.change(&id, |card| {
        crate::reviewing::tell(card, "step", "push");
    });
    board.stop();
    let board = opened(&folder);
    assert_eq!(told(&board, &id, "step"), "");
}

#[test]
fn a_pull_request_that_cannot_be_opened_keeps_the_review_and_is_tried_again_by_hand() {
    let Bench { folder, board } = bench("unopened");
    let id = built(&folder, &board);
    let (origin, away) = (folder.0.join("origin"), folder.0.join("away"));
    fs::rename(&origin, &away).unwrap();
    let card = finishes(&board, &id);
    assert_eq!((text(&card, "state"), openings(&card)), ("idle", 0));
    assert!(!told(&board, &id, "failed").is_empty());
    assert_eq!(told(&board, &id, "broke"), "push");
    assert_eq!(told(&board, &id, "step"), "");
    assert_eq!(told(&board, &id, "done"), told(&board, &id, "print"));
    board.stop();
    let board = opened(&folder);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(board.working(), 0);
    fs::rename(&away, &origin).unwrap();
    let line = format!("POST /api/cards/{id}/deliver");
    let mut stream = board.listen(admin(), "");
    assert_eq!(call(&board, &admin(), (&line, "{}")).0, 200);
    assert_eq!(steps(&mut stream), ["push", "create"]);
    let card = board.flow.card(&id).unwrap();
    assert_eq!((openings(&card.0), creations(&folder)), (1, 1));
    for name in ["failed", "broke", "step"] {
        assert_eq!(told(&board, &id, name), "");
    }
    assert!(!folder.read("acts").contains("review skip"));
}

#[test]
fn a_turn_in_review_goes_back_to_reading_and_pushes_only_once_there_is_a_pull_request() {
    let bench = bench("again");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    let before = told(board, &id, "print");
    let tree = PathBuf::from(board.flow.card(&id).unwrap().text("worktree")).join("api");
    let turns = |words: &str, left: &str| {
        fs::write(tree.join("late.ts"), left).unwrap();
        let line = format!("POST /api/cards/{id}/message");
        assert_eq!(call(board, &admin(), (&line, words)).0, 200);
        waited(|| board.working() == 0);
        assert!(!crate::git::dirty(&board.flow.programs, &tree));
    };
    turns(r#"{"text":"go on"}"#, "late\n");
    assert_ne!(told(board, &id, "print"), before);
    assert!(!remote(folder) && creations(folder) == 0);
    finishes(board, &id);
    turns(r#"{"text":"go on"}"#, "later\n");
    let pushed = crate::testing::programs().run(
        &["git", "diff", "HEAD", "origin/task/task-000000-ship-it"],
        &tree,
    );
    assert!(pushed.ok && pushed.out.is_empty(), "{}", pushed.err);
    assert_ne!(told(board, &id, "print"), told(board, &id, "done"));
}

#[test]
fn a_task_counts_as_working_until_the_reading_its_turn_owes_has_begun() {
    let bench = bench("between");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    let tree = PathBuf::from(board.flow.card(&id).unwrap().text("worktree")).join("api");
    fs::write(tree.join("late.ts"), "late\n").unwrap();
    let ended = crate::runner::Ended {
        ok: true,
        ..Default::default()
    };
    board
        .flow
        .store
        .change(&id, |card| crate::due::owe(card, &ended));
    let (flow, named) = (board.flow.clone(), id.clone());
    let mut follows = None;
    let held = board.flow.builds_now(&id, || {
        follows = Some(std::thread::spawn(move || flow.followed_up(&named, &ended)));
        waited(|| {
            let card = board.flow.card(&id).unwrap();
            crate::owing::owing(&card) && !crate::due::owed(&card)
        });
        match board.working() {
            0 => Err("the task counts as finished".to_string()),
            _ => Ok(()),
        }
    });
    follows.unwrap().join().unwrap();
    assert_eq!(held, Some(Ok(())));
    waited(|| board.working() == 0);
    assert!(!crate::owing::owing(&board.flow.card(&id).unwrap()));
}

fn ends_the_review(board: &Board, id: &str) -> Option<String> {
    let print = told(board, id, "print");
    let claim = board.flow.store.change(id, |card| {
        crate::reviewing::tell(card, "done", &print);
        crate::concluding::concluded(card)
    });
    let claim = claim.flatten();
    assert!(claim.is_some());
    claim
}

#[test]
fn a_message_sent_as_the_review_ends_waits_for_the_pull_request_and_changes_nothing_in_it() {
    let bench = bench("overtaken");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    let tree = PathBuf::from(board.flow.card(&id).unwrap().text("worktree")).join("api");
    let head = || crate::syncing::head(&board.flow.programs, &tree);
    let reviewed = head();
    let claim = ends_the_review(board, &id);
    let line = format!("POST /api/cards/{id}/message");
    let words = r#"{"text":"zzafter the review"}"#;
    assert_eq!(call(board, &admin(), (&line, words)).0, 200);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!folder.read("log").contains("zzafter"));
    assert_eq!(head(), reviewed);
    board.flow.opening(&id, claim);
    waited(|| folder.read("log").contains("zzafter") && board.working() == 0);
    let log = folder.read("log");
    assert_eq!(creations(folder), 1);
    assert!(log.find("gh pr create").unwrap() < log.find("zzafter").unwrap());
}

#[test]
fn nothing_is_published_when_the_task_moved_on_after_its_review_ended() {
    let bench = bench("moved-on");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    let tree = PathBuf::from(board.flow.card(&id).unwrap().text("worktree")).join("api");
    let claim = ends_the_review(board, &id);
    fs::write(tree.join("late.ts"), "late\n").unwrap();
    board
        .flow
        .store
        .change(&id, |card| card.say("state", "running"));
    board.flow.opening(&id, claim);
    waited(|| !board.flow.errands.on(&id));
    assert!(!remote(folder) && creations(folder) == 0);
    fs::remove_file(tree.join("late.ts")).unwrap();
    board
        .flow
        .store
        .change(&id, |card| card.say("state", "idle"));
    let claim = ends_the_review(board, &id);
    let line = format!("POST /api/cards/{id}/reviewed");
    let undone = format!(r#"{{"print":"{}","on":false}}"#, told(board, &id, "print"));
    assert_eq!(call(board, &admin(), (&line, &undone)).0, 200);
    board.flow.opening(&id, claim);
    waited(|| board.working() == 0);
    assert!(!remote(folder) && creations(folder) == 0);
}

fn lifted(folder: &Scratch) -> bool {
    let marks = fs::read_dir(folder.0.join("home/board/reviewed"));
    marks.is_ok_and(|all| all.count() > 0)
}

fn approves(board: &Board, id: &str, print: &str) -> u16 {
    let line = format!("POST /api/cards/{id}/reviewed");
    let body = format!(r#"{{"print":"{print}","on":true}}"#);
    call(board, &admin(), (&line, &body)).0
}

#[test]
fn an_approval_counts_only_for_the_changes_as_they_are_once_the_agent_rests() {
    let bench = bench("resting");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    let print = told(board, &id, "print");
    let state = |state: &str| {
        let store = &board.flow.store;
        store.change(&id, |card| card.say("state", state));
    };
    for busy in ["running", "waiting"] {
        state(busy);
        assert_eq!(approves(board, &id, &print), 409, "{busy}");
        assert!(told(board, &id, "done").is_empty() && !lifted(folder));
    }
    state("idle");
    let tree = PathBuf::from(board.flow.card(&id).unwrap().text("worktree")).join("api");
    fs::write(tree.join("late.ts"), "late\n").unwrap();
    assert_eq!(approves(board, &id, &print), 200);
    waited(|| board.working() == 0 && told(board, &id, "print") != print);
    assert_ne!(told(board, &id, "done"), told(board, &id, "print"));
    assert!(!remote(folder) && creations(folder) == 0 && !lifted(folder));
    fs::write(tree.join("late.ts"), "later\n").unwrap();
    assert_eq!(approves(board, &id, &print), 409);
    fs::remove_file(tree.join("late.ts")).unwrap();
    assert_eq!(approves(board, &id, &print), 200);
    waited(|| board.working() == 0);
    assert!(lifted(folder) && creations(folder) == 1);
    state("running");
    assert_eq!(approves(board, &id, &told(board, &id, "print")), 200);
}

#[test]
fn a_turn_after_a_pull_request_that_failed_to_open_is_still_asked_before_it_publishes() {
    let bench = bench("refailed");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    fs::rename(folder.0.join("origin"), folder.0.join("away")).unwrap();
    finishes(board, &id);
    assert!(!told(board, &id, "failed").is_empty());
    assert_eq!(told(board, &id, "done"), told(board, &id, "print"));
    assert!(!lifted(folder));
    let store = &board.flow.store;
    store.change(&id, |card| card.say("state", "running"));
    assert!(!lifted(folder));
}

#[test]
fn what_changes_between_the_last_look_and_the_commit_is_not_published() {
    let bench = bench("slipped");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    ends_the_review(board, &id);
    let tree = PathBuf::from(board.flow.card(&id).unwrap().text("worktree")).join("api");
    fs::write(tree.join("late.ts"), "late\n").unwrap();
    let done = board.flow.delivery.deliver(&board.flow, &id, "Built");
    assert!(done.is_err());
    assert!(!remote(folder) && creations(folder) == 0);
}

#[test]
fn a_pull_request_the_person_let_the_agent_open_is_recognised_and_no_other_is_opened() {
    let bench = bench("allowed");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    assert!(!lifted(folder));
    folder.write("log.created", "");
    let line = format!("POST /api/cards/{id}/message");
    assert_eq!(call(board, &admin(), (&line, r#"{"text":"go on"}"#)).0, 200);
    waited(|| board.working() == 0);
    let card = board.flow.card(&id).unwrap();
    assert_eq!(text(card.0.get("pull").unwrap(), "url"), "https://g/1");
    assert_eq!((openings(&card.0), creations(folder)), (1, 0));
    assert!(lifted(folder) && card.is("column", "review"));
    finishes(board, &id);
    let card = board.flow.card(&id).unwrap();
    assert_eq!((openings(&card.0), creations(folder)), (1, 0));
}

#[test]
fn one_review_opens_every_pull_request_of_the_task_and_trying_again_opens_only_what_is_missing() {
    let bench = bench("several");
    let (board, folder) = (&bench.board, &bench.folder);
    repository(&folder.0.join("repos/web"));
    let origin = folder.0.join("other").to_string_lossy().into_owned();
    for line in [
        &["git", "clone", "-q", "--bare", "repos/web", "other"][..],
        &["git", "-C", "repos/web", "remote", "add", "origin", &origin],
        &["git", "-C", "repos/web", "fetch", "-q", "origin"],
    ] {
        assert!(crate::testing::programs().run(line, &folder.0).ok);
    }
    let id = built(folder, board);
    let root = PathBuf::from(board.flow.card(&id).unwrap().text("worktree"));
    for name in ["api", "web"] {
        fs::write(root.join(name).join("both.ts"), "both\n").unwrap();
    }
    fs::rename(folder.0.join("other"), folder.0.join("away")).unwrap();
    let card = finishes(board, &id);
    assert_eq!((openings(&card), creations(folder)), (1, 1));
    assert!(!told(board, &id, "failed").is_empty());
    folder.write("log.state", "MERGED");
    board.flow.delivery.refresh(&board.flow);
    assert!(board.flow.card(&id).unwrap().is("column", "review"));
    fs::rename(folder.0.join("away"), folder.0.join("other")).unwrap();
    let line = format!("POST /api/cards/{id}/deliver");
    assert_eq!(call(board, &admin(), (&line, "{}")).0, 200);
    let card = board.flow.card(&id).unwrap();
    assert_eq!((openings(&card.0), creations(folder)), (2, 2));
    assert_eq!(told(board, &id, "failed"), "");
}

fn reopened(folder: &Scratch, board: &Arc<Board>, (id, name): (&str, &str)) -> Arc<Board> {
    board.flow.store.change(id, |card| {
        crate::owing::owe(card, name, crate::value::object(Vec::new()));
    });
    board.stop();
    opened(folder)
}

fn paid_up(board: &Board, id: &str) -> crate::card::Card {
    waited(|| board.working() == 0);
    let card = board.flow.card(id).unwrap();
    assert!(!crate::owing::owing(&card), "{}", card.0.to_json());
    card
}

#[test]
fn a_title_and_a_priority_asked_for_as_the_server_stopped_are_asked_again_and_never_replace_the_person_s()
 {
    use crate::value::string;
    let Bench { folder, board } = bench("untitled");
    let (_, made) = call(&board, &admin(), ("POST /api/cards", r#"{"title":"Ship"}"#));
    let id = text(&made, "id").to_string();
    waited(|| board.working() == 0);
    folder.write(
        "log.titled",
        "{\"type\":\"result\",\"text\":\"Free shipping\"}\n",
    );
    folder.write(
        "log.priorityd",
        "{\"type\":\"result\",\"text\":\"\",\"priority\":\"high\"}\n",
    );
    let given = |board: &Board, by: &str, ranked: (&str, &str)| {
        board.flow.store.change(&id, |card| {
            for (name, value) in [("title", "Ship"), ("titleBy", by)] {
                card.set(name, string(value));
            }
            card.prioritize(ranked.0, ranked.1);
        });
    };
    let told =
        |card: &crate::card::Card| ["title", "priority"].map(|name| card.text(name).to_string());
    given(&board, "request", ("none", ""));
    let board = reopened(&folder, &board, (&id, crate::owing::TITLE));
    assert_eq!(told(&paid_up(&board, &id)), ["Free shipping", "high"]);
    given(&board, "hand", ("low", "hand"));
    folder.write("log.title", "");
    let board = reopened(&folder, &board, (&id, crate::owing::TITLE));
    assert_eq!(told(&paid_up(&board, &id)), ["Ship", "low"]);
    assert_eq!(folder.read("log.title"), "");
    given(&board, "request", ("low", "hand"));
    let board = reopened(&folder, &board, (&id, crate::owing::TITLE));
    assert_eq!(told(&paid_up(&board, &id)), ["Free shipping", "low"]);
    board.stop();
}

#[test]
fn a_task_an_older_board_kept_with_no_priority_is_medium_once_it_opens_and_no_model_is_asked() {
    let folder = Scratch::new("unranked");
    let kept = |id: &str, more: &str| {
        format!(r#"{{"id":"{id}","title":"Ship {id}","column":"backlog","state":"idle"{more}}}"#)
    };
    let cards = [
        kept("none", r#","priority":"none","priorityBy":"""#),
        kept("hand", r#","priority":"none","priorityBy":"hand""#),
        kept("older", ""),
        kept("high", r#","priority":"high","priorityBy":"agent""#),
    ];
    folder.write("home/board/cards.json", &format!("[{}]", cards.join(",")));
    let board = opened(&folder);
    waited(|| board.working() == 0);
    let read = |id: &str| {
        let card = board.flow.card(id).unwrap();
        ["priority", "priorityBy"].map(|name| card.text(name).to_string())
    };
    assert_eq!(read("none"), ["medium", ""]);
    assert_eq!(read("hand"), ["medium", "hand"]);
    assert_eq!(read("older"), ["medium", ""]);
    assert_eq!(read("high"), ["high", "agent"]);
    assert!(!folder.0.join("log.priority").exists());
    board.stop();
}

#[test]
fn the_first_plan_or_the_end_of_a_first_turn_names_a_task_again_and_a_stop_leaves_it_owed() {
    let Bench { folder, board } = bench("understood");
    let asks = |board: &Board, words: &str| {
        let long = format!("{words} {}", "and keep every filter of the list ".repeat(3));
        let body = format!(r#"{{"title":"{long}","start":true}}"#);
        let (_, made) = call(board, &admin(), ("POST /api/cards", &body));
        text(&made, "id").to_string()
    };
    let titled = |title: &str| format!("{{\"type\":\"result\",\"text\":\"{title}\"}}\n");
    for (words, title) in [
        ("Ship plansteps", "Kept filters"),
        ("Then go on", "Kept order"),
    ] {
        folder.write("log.titled", &titled(title));
        folder.write("log.title", "");
        let id = asks(&board, words);
        waited(|| !crate::owing::owing(&board.flow.card(&id).unwrap()));
        waited(|| folder.read("log.title").lines().count() == 2);
        waited(|| board.flow.card(&id).unwrap().is("title", title));
    }
    let id = asks(&board, "Ship plansteps");
    waited(|| folder.read("log.title").lines().count() == 4);
    waited(|| !crate::owing::owing(&board.flow.card(&id).unwrap()));
    folder.write("log.titled", &titled("Late name"));
    let board = reopened(&folder, &board, (&id, crate::owing::UNDERSTOOD));
    waited(|| board.flow.card(&id).unwrap().is("title", "Late name"));
    board.flow.store.change(&id, |card| {
        card.set("title", crate::value::string("Mine"));
        card.set("titleBy", crate::value::string("hand"));
    });
    waited(|| board.working() == 0);
    let board = reopened(&folder, &board, (&id, crate::owing::UNDERSTOOD));
    assert_eq!(paid_up(&board, &id).text("title"), "Mine");
    board.stop();
}

struct Tracked {
    standing: String,
    sent: std::sync::Mutex<Vec<(String, String)>>,
}

impl Tracked {
    fn posts(&self, part: &str) -> usize {
        let sent = self.sent.lock().unwrap();
        let sent = sent.iter().filter(|(_, body)| !body.is_empty());
        sent.filter(|(url, _)| url.ends_with(part)).count()
    }
}

impl Http for Tracked {
    fn post(
        &self,
        url: &str,
        _: &sdk::ports::Headers,
        body: &str,
    ) -> Result<sdk::ports::Reply, String> {
        let mut sent = self.sent.lock().unwrap();
        sent.push((url.to_string(), body.to_string()));
        let body = match url {
            url if url.contains("fields=status,comment") => &self.standing,
            url if url.ends_with("/transitions") && body.is_empty() => {
                r#"{"transitions":[{"id":"4","name":"Go","to":{"name":"In Review"}}]}"#
            }
            _ => "{}",
        };
        Ok(sdk::ports::Reply {
            status: 200,
            body: body.to_string(),
        })
    }

    fn get(&self, url: &str, headers: &sdk::ports::Headers) -> Result<sdk::ports::Reply, String> {
        self.post(url, headers, "")
    }

    fn stream(
        &self,
        _: &str,
        _: &sdk::ports::Headers,
        _: &str,
        _: sdk::ports::Chunks,
    ) -> Result<sdk::ports::Head, String> {
        Err("no stream".to_string())
    }
}

const OPENED: &str = "Pull request opened by the agent: https://g/1";

fn on_jira((status, category): (&str, &str), said: &str) -> (Arc<Tracked>, String) {
    use crate::value::string;
    let folder = Scratch::new("issue");
    for (name, value) in [("URL", "https://jira.test"), ("USER", "u"), ("TOKEN", "t")] {
        folder.write(&format!("jira.{name}"), value);
    }
    let http = Arc::new(Tracked {
        standing: format!(
            r#"{{"fields":{{"status":{{"name":"{status}","statusCategory":{{"key":"{category}"}}}},"comment":{{"comments":[{{"body":"{said}"}}]}}}}}}"#
        ),
        sent: std::sync::Mutex::default(),
    });
    let board = opened_with(&folder, http.clone());
    let fields = vec![
        ("source", string("jira")),
        ("key", string("A-1")),
        ("column", string("review")),
        ("jiraStatus", string("In Progress")),
    ];
    let mut card = crate::card::Card::blank("a", fields);
    crate::issuing::due(&mut card, crate::issuing::Stage::Reviewed, Some(OPENED));
    board.flow.store.add(card, true);
    board.stop();
    assert_eq!(http.posts(""), 0);
    let board = opened_with(&folder, http.clone());
    let status = paid_up(&board, "a").text("jiraStatus").to_string();
    board.stop();
    let again = (http.posts("/transitions"), http.posts("/comment"));
    let board = opened_with(&folder, http.clone());
    paid_up(&board, "a");
    board.stop();
    assert_eq!((http.posts("/transitions"), http.posts("/comment")), again);
    (http, status)
}

#[test]
fn an_issue_left_behind_by_a_stop_is_moved_once_and_one_already_there_or_further_on_is_left() {
    let (http, status) = on_jira(("In Progress", "indeterminate"), OPENED);
    assert_eq!((http.posts("/transitions"), http.posts("/comment")), (1, 0));
    assert_eq!(status, "In Review");
    for there in [
        ("In Review", "indeterminate"),
        ("Released", "done"),
        ("QA", "indeterminate"),
    ] {
        let (http, status) = on_jira(there, "something else");
        assert_eq!((http.posts("/transitions"), http.posts("/comment")), (0, 1));
        assert_eq!(status, there.0);
    }
}

fn shipped(folder: &Scratch, board: &Arc<Board>, left: &str) -> (Arc<Board>, String, PathBuf) {
    let id = built(folder, board);
    finishes(board, &id);
    let tree = PathBuf::from(text(&board.flow.card(&id).unwrap().0, "worktree")).join("api");
    let run = |line: &[&str]| {
        let ran = crate::testing::programs().run(line, &tree);
        assert!(ran.ok, "{}", ran.err);
    };
    let head = crate::testing::programs().run(&["git", "rev-parse", "HEAD"], &tree);
    let head = head.out.trim().to_string();
    match left {
        "uncommitted" => fs::write(tree.join("late.ts"), "late\n").unwrap(),
        "unpushed" => {
            fs::write(tree.join("late.ts"), "late\n").unwrap();
            run(&["git", "add", "late.ts"]);
            run(&["git", "commit", "-q", "-m", "late"]);
        }
        "squashed" => {
            let card = board.flow.card(&id).unwrap();
            run(&[
                "git",
                "push",
                "-q",
                "origin",
                "--delete",
                card.text("branch"),
            ]);
        }
        _ => {}
    }
    board.flow.store.change(&id, |card| {
        let mut trees = crate::tasks::trees_of(card);
        let mut pull = trees[0].get("pull").unwrap().clone();
        crate::value::set(&mut pull, "state", crate::value::string("MERGED"));
        if left == "squashed" {
            crate::value::set(&mut pull, "head", crate::value::string(&head));
        }
        crate::value::set(&mut trees[0], "pull", pull);
        card.set("trees", Value::Array(trees));
        card.say("column", "done");
    });
    let board = reopened(folder, board, (&id, crate::owing::FOLDER));
    (board, id, tree)
}

#[test]
fn the_folder_of_a_merged_task_goes_after_a_stop_unless_it_holds_work_found_nowhere_else() {
    for (left, kept) in [
        ("clean", false),
        ("squashed", false),
        ("uncommitted", true),
        ("unpushed", true),
    ] {
        let Bench { folder, board } = bench(left);
        let (board, id, tree) = shipped(&folder, &board, left);
        paid_up(&board, &id);
        assert_eq!(tree.exists(), kept, "{left}");
        assert_eq!(tree.join("late.ts").exists(), kept, "{left}");
        board.stop();
    }
}

#[test]
fn a_task_built_before_this_waits_in_review_unread_and_may_open_its_pull_request_without_one() {
    let Bench { folder, board } = bench("offered");
    let id = caught(&folder, board, |card| {
        card.set("tiers", parsed(r#"{"review":{"model":"b:two"}}"#));
    });
    let board = opened(&folder);
    in_review(&board, &id);
    let card = board.flow.card(&id).unwrap();
    assert!(card.0.get("opinion").is_none() && !crate::owing::owing(&card));
    assert_eq!(creations(&folder), 0);
    let line = format!("POST /api/cards/{id}/deliver");
    assert_eq!(call(&board, &admin(), (&line, "{}")).0, 200);
    waited(|| board.working() == 0);
    let card = board.flow.card(&id).unwrap();
    assert_eq!((openings(&card.0), creations(&folder)), (1, 1));
    assert!(
        folder
            .read("acts")
            .contains(&format!("ana review skip task={id}"))
    );
}

#[test]
fn a_plan_approved_as_the_server_stopped_is_built_when_it_starts_again() {
    let Bench { folder, board } = bench("approved");
    let id = caught(&folder, board, |card| {
        crate::starting::begin(card, ("The plan is approved: ship it", &[]), "working");
    });
    let board = opened(&folder);
    waited(|| folder.read("log").contains("The plan is approved: ship it"));
    let card = board.flow.card(&id).unwrap();
    assert!(restarts(&card.0) == 1 && !kinds(&card.0).contains(&"error"));
    board.stop();
}

#[test]
fn trying_again_goes_on_in_the_review_with_what_is_already_there_and_never_plans_again() {
    for (name, route, body) in [
        ("retry-message", "message", r#"{"text":"go on"}"#),
        ("retry-start", "start", "{}"),
    ] {
        let bench = bench(name);
        let (board, folder) = (&bench.board, &bench.folder);
        let id = delivered(folder, board);
        let line = format!("POST /api/cards/{id}/{route}");
        assert_eq!(call(board, &admin(), (&line, body)).0, 200);
        waited(|| folder.read("log").contains("--permission-mode"));
        let log = folder.read("log");
        assert!(log.contains("--permission-mode accept_edits"), "{log}");
        assert!(log.contains("The person approved this plan:\n\n# The plan"));
        assert!(
            log.contains("commit ") && log.contains("feat: ship it"),
            "{log}"
        );
        assert!(log.contains("pull request #1 https://g/1 is open; it conflicts with main"));
        let column = match name {
            "retry-message" => "review",
            _ => "working",
        };
        until(board, &id, |card| text(card, "column") == column);
    }
}

#[test]
fn a_task_sent_back_to_planning_returns_to_its_delivery_when_asked() {
    let bench = bench("sent-back");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = delivered(folder, board);
    let trap = |state: &str| {
        board.flow.store.change(&id, |card| {
            card.say("column", "planning");
            card.say("planState", "pending");
            card.say("plan", "# Only check");
            card.say("state", state);
        });
    };
    let line = format!("POST /api/cards/{id}/plan");
    trap("running");
    let give = (&*line, r#"{"choice":"return"}"#);
    assert_eq!(call(board, &admin(), give).0, 409);
    assert!(board.flow.card(&id).unwrap().is("column", "planning"));
    trap("waiting");
    assert_eq!(call(board, &approver(), give).0, 403);
    let (status, card) = call(board, &admin(), give);
    assert_eq!((status, text(&card, "column")), (200, "review"));
    assert_eq!(text(&card, "plan"), "# The plan");
    assert!(folder.read("acts").contains("ana plan return"));
    assert_eq!(call(board, &admin(), give).0, 409);
    trap("waiting");
    let fix = format!("POST /api/cards/{id}/fix");
    let (status, told) = call(board, &admin(), (&fix, r#"{"what":"conflict"}"#));
    assert_eq!(status, 200, "{}", told.to_json());
    waited(|| folder.read("log").contains("git merge origin/main"));
    assert!(
        folder
            .read("log")
            .contains("--permission-mode accept_edits")
    );
    assert!(board.flow.card(&id).unwrap().is("column", "working"));
}

#[test]
fn whoever_drives_a_task_decides_the_language_its_agents_write_in() {
    let Bench { folder, board } = bench("spoken");
    let body = r#"{"title":"go on\nwith it","start":true}"#;
    let (_, made) = call(&board, &admin(), ("POST /api/cards?language=pt-BR", body));
    let id = text(&made, "id").to_string();
    until(&board, &id, |card| kinds(card).contains(&"result"));
    let asked = |language: &str| {
        let log = folder.read("log");
        let wanted = format!("--setting language={language}");
        log.lines().filter(|line| line.contains(&wanted)).count()
    };
    waited(|| asked("Portuguese") > 0);
    waited(|| folder.read("log.title").starts_with("title "));
    let title = folder.read("log.title");
    assert!(title.contains("--setting language=Portuguese"), "{title}");
    let say = format!("POST /api/cards/{id}/message?language=de");
    assert_eq!(call(&board, &admin(), (&say, r#"{"text":"go on"}"#)).0, 200);
    waited(|| asked("German") > 0);
    let look = format!("GET /api/cards/{id}/diff?language=fr");
    call(&board, &admin(), (&look, ""));
    assert_eq!(asked("French"), 0);
}

#[test]
fn a_job_s_log_is_read_only_when_asked_and_whoever_drives_stops_it() {
    let bench = bench("jobs");
    let (board, folder) = (&bench.board, &bench.folder);
    let body = r#"{"title":"apart here","start":true}"#;
    let (_, made) = call(board, &admin(), ("POST /api/cards", body));
    let id = text(&made, "id").to_string();
    until(board, &id, |card| list(card, "jobs").len() == 1);
    assert_eq!(board.working(), 1);
    assert!(!folder.read("log").contains("look"));
    let path = format!("GET /api/cards/{id}/job");
    let read = || {
        let asked = Asked {
            method: "GET",
            path: &path[4..],
            query: "job=bg_1",
            body: b"",
        };
        let reply = board.answer(&asked, &person("davi", Role::Viewer, false));
        json::parse(&String::from_utf8(reply.body).unwrap()).unwrap()
    };
    let log = read();
    assert_eq!((text(&log, "text"), whole(&log, "end")), ("one!", Some(4)));
    assert_eq!(log.get("kept"), Some(&Value::Bool(false)));
    let stop = format!("DELETE /api/cards/{id}/job");
    let stop = (&*stop, r#"{"job":"bg_1"}"#);
    let viewer = person("davi", Role::Viewer, false);
    assert_eq!(call(board, &viewer, stop).0, 403);
    assert_eq!(call(board, &admin(), stop).0, 200);
    until(board, &id, |card| {
        text(&list(card, "jobs")[0], "state") == "stopped"
    });
    assert_eq!(call(board, &admin(), stop).0, 409);
    assert!(folder.read("acts").contains("ana job stop"));
    board.stop();
    let log = read();
    assert_eq!(text(&log, "text"), "one!");
    assert_eq!(log.get("kept"), Some(&Value::Bool(true)));
}

fn helped(board: &Board) -> String {
    let body = r#"{"title":"helper here","start":true}"#;
    let (_, made) = call(board, &admin(), ("POST /api/cards", body));
    let id = text(&made, "id").to_string();
    until(board, &id, |card| text(card, "state") == "waiting");
    id
}

fn agent_of(board: &Board, id: &str) -> Value {
    let asked = Asked {
        method: "GET",
        path: &format!("/api/cards/{id}/agent"),
        query: "agent=explore-1",
        body: b"",
    };
    let reply = board.answer(&asked, &person("davi", Role::Viewer, false));
    parsed(&String::from_utf8(reply.body).unwrap())
}

fn row_of(card: &Value) -> Value {
    let items = list(card, "items").iter();
    let rows: Vec<&Value> = items.filter(|item| text(item, "kind") == "agent").collect();
    assert_eq!(rows.len(), 1);
    rows[0].clone()
}

fn allowed_on(board: &Board, id: &str) -> Value {
    let answer = format!("POST /api/cards/{id}/answer");
    let yes = (&*answer, r#"{"asked":4,"choice":"yes"}"#);
    assert_eq!(call(board, &admin(), yes).0, 200);
    until(board, id, |card| text(card, "state") == "idle")
}

#[test]
fn a_person_follows_an_agent_answers_it_and_writes_to_it() {
    let bench = bench("helper");
    let board = &bench.board;
    let id = helped(board);
    let last = || {
        let found = agent_of(board, &id);
        text(list(&found, "items").last().unwrap(), "text").to_string()
    };
    let card = board.flow.card(&id).unwrap();
    assert_eq!(text(card.items().last().unwrap(), "from"), "explore-1");
    assert_eq!(kinds(&agent_of(board, &id)), ["user", "tool"]);
    let card = allowed_on(board, &id);
    assert_eq!(text(&row_of(&card), "status"), "done");
    assert_eq!(kinds(&agent_of(board, &id)).last(), Some(&"result"));
    assert_eq!(last(), "Found it");
    let tell = format!("POST /api/cards/{id}/agent");
    let there = (&*tell, r#"{"agent":"explore-1","text":"and there?"}"#);
    let viewer = person("davi", Role::Viewer, false);
    assert_eq!(call(board, &viewer, there).0, 403);
    assert_eq!(call(board, &admin(), there).0, 200);
    waited(|| last() == "There too");
    row_of(&until(board, &id, |card| text(card, "state") == "idle"));
    let nobody = (&*tell, r#"{"agent":"explore-9","text":"hi"}"#);
    assert_eq!(call(board, &admin(), nobody).0, 404);
    assert!(bench.folder.read("acts").contains("ana agent message"));
    board.stop();
    assert_eq!(call(board, &admin(), there).0, 409);
}

#[test]
fn a_person_stops_one_agent_and_only_while_it_runs() {
    let bench = bench("helper-stop");
    let board = &bench.board;
    let id = helped(board);
    allowed_on(board, &id);
    let tell = format!("POST /api/cards/{id}/agent");
    let wait = (&*tell, r#"{"agent":"explore-1","text":"wait for me"}"#);
    assert_eq!(call(board, &admin(), wait).0, 200);
    until(board, &id, |card| text(card, "state") == "running");
    waited(|| text(&agent_of(board, &id), "state") == "running");
    let stop = format!("DELETE /api/cards/{id}/agent");
    let stop = (&*stop, r#"{"agent":"explore-1"}"#);
    assert_eq!(call(board, &admin(), stop).0, 200);
    let card = until(board, &id, |card| text(card, "state") == "idle");
    assert_eq!(row_of(&card).get("stopped"), Some(&Value::Bool(true)));
    assert_eq!(text(&agent_of(board, &id), "state"), "stopped");
    assert_eq!(call(board, &admin(), stop).0, 409);
    assert!(bench.folder.read("acts").contains("ana agent stop"));
    board.stop();
}

mod connected;
mod consulting;
mod drawing;
mod prototyping;
mod returning;
mod reviving;
mod reworked;

#[test]
fn a_squad_s_month_is_told_to_whoever_works_in_it_and_who_spent_it_only_to_an_administrator() {
    let bench = bench("squad-spent");
    let (board, folder) = (&bench.board, &bench.folder);
    let path = folder.text();
    let squad = format!(r#"{{"name":"Shop","folders":["{path}"]}}"#);
    let (status, made) = call(board, &admin(), ("POST /api/projects", &squad));
    assert_eq!(status, 200, "{}", made.to_json());
    let squad = text(&made, "id").to_string();
    let bia = person("bia", Role::Operator, false);
    for (who, session) in [(&admin(), "1-ana"), (&bia, "2-bia")] {
        let task = format!(r#"{{"title":"Ship","project":"{squad}"}}"#);
        let (_, card) = call(board, who, ("POST /api/cards", &task));
        let id = text(&card, "id").to_string();
        let set = |card: &mut crate::card::Card| card.say("session", session);
        board.flow.store.change(&id, set);
        let line = |at: u64, cost: &str| {
            format!(r#"{{"model":"claude:m","at":{at},"input":5,"cost":{cost},"from":"server"}}"#)
        };
        let kept = format!("{}\n{}\n", line(900_000, "9"), line(9_000_000, "2.5"));
        folder.write(&format!("home/sessions/{session}.usage"), &kept);
    }
    let read = |who: &Person| {
        let line = format!("GET /api/projects/{squad}/spent?since=1800000");
        call(board, who, (&line, ""))
    };
    let (_, told) = read(&admin());
    assert_eq!(told.get("spent"), Some(&Value::Number(5.0)));
    let who = list(&told, "who").iter().map(|each| text(each, "id"));
    assert_eq!(who.collect::<Vec<_>>(), ["ana", "bia"]);
    assert_eq!(read(&bia).1.to_json(), r#"{"limit":null}"#);
    let limit = format!("PUT /api/projects/{squad}");
    assert_eq!(call(board, &bia, (&limit, r#"{"limit":4}"#)).0, 403);
    assert_eq!(call(board, &admin(), (&limit, r#"{"limit":4}"#)).0, 200);
    let (_, told) = read(&bia);
    assert_eq!(told.get("spent"), Some(&Value::Number(5.0)));
    assert_eq!(told.get("limit"), Some(&Value::Number(4.0)));
    assert!(told.get("who").is_none());
    let own = "GET /api/usage?since=1800000&tasks=1";
    for (who, cost) in [(&admin(), 5.0), (&bia, 2.5)] {
        let (_, told) = call(board, who, (own, ""));
        assert_eq!(told.get("cost"), Some(&Value::Number(cost)), "{}", who.id);
    }
    let gone = "GET /api/projects/00000000-0000-4000-8000-00000000dead/spent";
    assert_eq!(call(board, &bia, (gone, "")).0, 404);
    let bad = format!("GET /api/projects/{squad}/spent?since=soon");
    assert_eq!(call(board, &bia, (&bad, "")).0, 400);
    board.stop();
}

#[test]
fn a_person_reads_only_their_own_usage_and_an_administrator_everyones() {
    let bench = bench("usage");
    let board = &bench.board;
    for (id, who) in [("1-ana", "ana"), ("2-bia", "bia")] {
        let line = format!(
            r#"{{"model":"claude:claude-opus-5-6","at":1000,"input":5,"cost":0.5,"from":"server","by":"{who}"}}"#
        );
        bench
            .folder
            .write(&format!("home/sessions/{id}.usage"), &format!("{line}\n"));
    }
    let read = |who: &Person, query: &str| {
        let line = format!("GET /api/usage?{query}");
        let (status, told) = call(board, who, (&line, ""));
        assert_eq!(status, 200, "{}", told.to_json());
        told
    };
    let calls = |told: &Value| whole(told, "calls").unwrap();
    let bia = person("bia", Role::Viewer, true);
    assert_eq!(calls(&read(&admin(), "")), 2);
    let told = read(&admin(), "edges=0,86400000");
    let bar = list(&told, "bars").first().cloned().unwrap();
    assert_eq!(bar.to_json(), r#"{"claude":[1,10]}"#, "cost and tokens");
    for name in ["tasks", "series", "who", "squad", "account", "model"] {
        assert!(told.get(name).and_then(Value::as_array).is_some(), "{name}");
    }
    assert_eq!(calls(&read(&admin(), "who=bia")), 1);
    assert_eq!(calls(&read(&bia, "")), 1);
    let other = read(&bia, "who=ana");
    assert_eq!((calls(&other), list(&other, "who").len()), (0, 1));
    assert!(!other.to_json().contains("ana"));
    assert_eq!(call(board, &bia, ("GET /api/usage?since=x", "")).0, 400);
}

fn heard_all(stream: &mut crate::Stream) -> String {
    let mut heard = String::new();
    while let Heard::Said(text) = stream.next(Duration::from_millis(200)) {
        heard.push_str(&text);
    }
    heard
}

#[test]
fn a_page_hears_every_task_in_brief_and_only_what_changed_in_the_one_it_shows() {
    let bench = bench("brief");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = started(folder, board);
    until(board, &id, |card| text(card, "state") == "waiting");
    let mut following = board.listen(admin(), &format!("brief=1&task={id}"));
    let mut others = board.listen(admin(), "brief=1");
    let change = (&*format!("PATCH /api/cards/{id}"), r#"{"title":"Renamed"}"#);
    assert_eq!(call(board, &admin(), change).0, 200);
    let heard = heard_all(&mut following);
    let whole = heard.find(r#""whole":{"id""#).unwrap();
    let patch = heard.find(r#""patch":{"set""#).unwrap();
    assert!(whole < patch && heard[patch..].contains("Renamed"));
    assert!(!heard[patch..].contains(r#""kind":"note""#));
    let heard = heard_all(&mut others);
    assert!(heard.contains(r#""glimpse":true"#) && !heard.contains(r#""patch""#));
    let (_, told) = call(board, &admin(), ("GET /api/state?brief=1", ""));
    assert!(told.to_json().contains(r#""glimpse":true"#));
    board.stop();
}

#[test]
fn a_person_neither_follows_nor_finds_a_task_they_may_not_see() {
    let bench = bench("unseen");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = started(folder, board);
    let bia = person("bia", Role::Operator, true);
    let mut hers = board.listen(bia.clone(), &format!("brief=1&task={id}"));
    let heard = heard_all(&mut hers);
    assert!(!heard.contains("whole"), "{heard}");
    let search = ("GET /api/search?words=ship", "");
    assert_eq!(list(&call(board, &bia, search).1, "found").len(), 0);
    let (_, told) = call(board, &admin(), search);
    assert_eq!(text(&list(&told, "found")[0], "id"), id);
    assert_eq!(
        call(board, &admin(), ("GET /api/search?words=s", "")).0,
        400
    );
    board.stop();
}
