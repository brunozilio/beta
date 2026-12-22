use super::*;
use crate::people::Person;
use crate::testing::{Folk, GH_API, Scratch, parsed, stubbed};
use crate::{Board, Opening};
use access::Role;
use std::fs;
use std::io::Write;
use std::sync::Arc;

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const ID: &str = "0000000e-0000-4000-8000-000000000000";

fn merged() -> Value {
    parsed(&format!(
        r#"{{"url":"https://github.com/acme/shop/pull/7","number":7,"state":"MERGED","commit":"{SHA}"}}"#
    ))
}

fn watched(since: u64) -> Value {
    target(&merged(), &parsed(r#"{"name":"shop"}"#), since).unwrap()
}

fn deployment(environment: &str, id: i64, state: &'static str) -> Deployment {
    Deployment {
        environment: environment.to_string(),
        id,
        state,
        link: format!("https://{environment}.acme.io"),
    }
}

fn events(items: &[Value]) -> Vec<(String, String)> {
    let pair = |each: &Value| {
        let event = text(each, "event").to_string();
        (event, text(each, "environment").to_string())
    };
    items.iter().map(pair).collect()
}

#[test]
fn a_merged_pull_request_with_its_commit_is_watched_and_one_without_is_not() {
    let found = watched(1);
    assert_eq!(text(&found, "repo"), "acme/shop");
    assert_eq!(text(&found, "host"), "github.com");
    assert_eq!(text(&found, "name"), "shop");
    let mut bare = merged();
    set(&mut bare, "commit", string(""));
    assert_eq!(target(&bare, &Value::Null, 1), None);
    set(&mut bare, "commit", string("not-a-sha"));
    assert_eq!(target(&bare, &Value::Null, 1), None);
}

#[test]
fn a_success_and_a_failure_become_rows_and_a_pending_one_does_not() {
    let found = Look::Found(vec![
        deployment("production", 4, "deployed"),
        deployment("staging", 5, "failed"),
        deployment("preview", 6, "pending"),
    ]);
    let (next, items) = advance(&watched(0), found, 1000);
    let wanted = [("deployed", "production"), ("deployFailed", "staging")];
    let wanted: Vec<(String, String)> = wanted
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(events(&items), wanted);
    assert_eq!(text(&items[0], "url"), "https://production.acme.io");
    assert_eq!(text(&items[0], "repo"), "shop");
    assert_eq!(list(&next.unwrap(), "seen").len(), 3);
}

#[test]
fn the_watch_ends_once_every_environment_settled_after_a_while_or_at_its_bound() {
    let settled = || Look::Found(vec![deployment("production", 4, "deployed")]);
    assert!(advance(&watched(0), settled(), SETTLE - 1).0.is_some());
    assert!(advance(&watched(0), settled(), SETTLE).0.is_none());
    let pending = || Look::Found(vec![deployment("production", 4, "pending")]);
    assert!(advance(&watched(0), pending(), SETTLE).0.is_some());
    assert!(advance(&watched(0), pending(), BOUND).0.is_none());
    assert!(
        advance(&watched(0), Look::Found(Vec::new()), SETTLE)
            .0
            .is_some()
    );
    assert!(advance(&watched(0), Look::Unread, BOUND - 1).0.is_some());
    assert_eq!(advance(&watched(0), Look::Never, 1), (None, Vec::new()));
}

#[test]
fn each_environment_is_told_once_and_a_finished_watch_is_dropped() {
    let mut card = Card::blank(ID, Vec::new());
    start(&mut card, vec![watched(0)]);
    start(&mut card, vec![watched(5)]);
    assert_eq!(list(&card.0, "deploying").len(), 1);
    let (next, items) = advance(
        &watched(0),
        Look::Found(vec![deployment("production", 4, "deployed")]),
        1,
    );
    let updates = vec![(watched(0), next)];
    assert_eq!(record(&mut card, &updates, items.clone()).len(), 1);
    assert!(watching(&card));
    assert!(record(&mut card, &[(watched(0), None)], items).is_empty());
    assert!(!watching(&card));
    assert_eq!(list(&card.0, "items").len(), 1);
}

fn opened(folder: &Scratch) -> Arc<Board> {
    folder.write("bin/agent", "#!/bin/sh\nexit 0\n");
    let agent = folder.0.join("bin/agent");
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&agent, fs::Permissions::from_mode(0o755)).unwrap();
    let path = folder.0.join("acts");
    let noted: crate::Noted =
        Arc::new(move |person: &Person, did: &str, fields: &[(&str, &str)]| {
            let mut file = fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(&path)
                .unwrap();
            let fields: Vec<String> = fields.iter().map(|(n, v)| format!(" {n}={v}")).collect();
            writeln!(file, "{} {did}{}", person.id, fields.concat()).unwrap();
        });
    Board::open(Opening {
        home: folder.0.join("home"),
        program: agent,
        workspace: folder.0.clone(),
        environment: stubbed(folder, GH_API),
        http: Arc::new(testkit::ScriptedHttp::default()),
        random: Arc::new(testkit::Fixed),
        noted,
        people: Arc::new(Folk::with(&[("ana", Role::Admin)])),
    })
    .unwrap()
}

fn reviewed(folder: &Scratch, board: &Board) {
    let tree = folder.0.join("tree");
    fs::create_dir_all(&tree).unwrap();
    let pull = parsed(r#"{"url":"https://github.com/acme/shop/pull/7","number":7,"state":"OPEN"}"#);
    let fields = vec![
        ("title", string("Ship it")),
        ("column", string("review")),
        ("worktree", string(tree.to_string_lossy())),
        ("repo", string(tree.to_string_lossy())),
        ("pull", pull),
    ];
    board.flow.store.add(Card::blank(ID, fields), true);
}

fn card(board: &Board) -> Card {
    board.flow.store.get(ID).unwrap()
}

fn deployed(board: &Board) -> Vec<(String, String)> {
    let all = events(list(&card(board).0, "items"));
    let ours = |(event, _): &(String, String)| event.starts_with("deploy");
    all.into_iter().filter(ours).collect()
}

#[test]
fn a_merge_starts_the_watch_and_each_deployment_of_its_commit_is_told_once() {
    let folder = Scratch::new("deploys");
    folder.write("sha", SHA);
    folder.write("deployments", "[]");
    folder.write("any", r#"[{"id":1,"environment":"production"}]"#);
    let board = opened(&folder);
    reviewed(&folder, &board);
    let flow = &board.flow;
    flow.delivery.refresh(flow);
    assert!(card(&board).is("column", "done"));
    assert!(watching(&card(&board)));
    flow.delivery.refresh(flow);
    assert!(deployed(&board).is_empty());
    folder.write(
        "deployments",
        r#"[{"id":8,"environment":"staging"},{"id":9,"environment":"production"}]"#,
    );
    folder.write(
        "status-8",
        r#"[{"state":"success","environment_url":"https://staging.acme.io"}]"#,
    );
    folder.write(
        "status-9",
        r#"[{"state":"failure","log_url":"https://github.com/acme/shop/actions/runs/3"}]"#,
    );
    flow.delivery.refresh(flow);
    flow.delivery.refresh(flow);
    let told = deployed(&board);
    let wanted = [("deployed", "staging"), ("deployFailed", "production")];
    let wanted: Vec<(String, String)> = wanted
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(told, wanted);
    assert!(watching(&card(&board)));
    let acts = folder.read("acts");
    assert!(
        acts.contains(&format!(
            "deployment task={ID} environment=staging outcome=succeeded sha={SHA}"
        )),
        "{acts}"
    );
    assert!(
        acts.contains("environment=production outcome=failed"),
        "{acts}"
    );
    board.stop();
}

#[test]
fn a_repository_without_deployments_shows_nothing_new_and_stops_being_watched() {
    let folder = Scratch::new("nodeploys");
    folder.write("sha", SHA);
    folder.write("deployments", "[]");
    folder.write("any", "[]");
    let board = opened(&folder);
    reviewed(&folder, &board);
    let flow = &board.flow;
    flow.delivery.refresh(flow);
    let before = list(&card(&board).0, "items").len();
    flow.delivery.refresh(flow);
    assert!(!watching(&card(&board)));
    assert_eq!(list(&card(&board).0, "items").len(), before);
    board.stop();
}
