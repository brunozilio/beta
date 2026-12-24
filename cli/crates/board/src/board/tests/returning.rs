use super::{
    Bench, admin, alive, bench, built, call, creations, finishes, openings, repository, shipped,
    told, until, waited,
};
use crate::Board;
use crate::card::Card;
use crate::tasks::trees_of;
use crate::testing::{Scratch, programs};
use crate::value::{list, set, string, text};
use json::Value;
use std::fs;
use std::path::PathBuf;

const BRANCH: &str = "task/task-000000-ship-it";

fn tells(board: &Board, id: &str, words: &str) {
    let line = format!("POST /api/cards/{id}/message");
    let body = format!(r#"{{"text":"{words}"}}"#);
    assert_eq!(call(board, &admin(), (&line, &body)).0, 200);
}

fn card(board: &Board, id: &str) -> Card {
    board.flow.card(id).unwrap()
}

fn rests(board: &Board, id: &str) -> Card {
    waited(|| board.working() == 0);
    card(board, id)
}

fn stays(card: &Card) -> String {
    card.0.get("stays").unwrap().to_json()
}

fn tree(board: &Board, id: &str) -> PathBuf {
    PathBuf::from(card(board, id).text("worktree")).join("api")
}

fn number(card: &Card) -> f64 {
    let pull = card.0.get("pull").unwrap();
    pull.get("number").and_then(Value::as_f64).unwrap_or(0.0)
}

fn git(folder: &Scratch, line: &[&str]) -> String {
    let ran = programs().run(&[&["git"], line].concat(), &folder.0);
    assert!(ran.ok, "{line:?}: {}", ran.err);
    ran.out.trim().to_string()
}

fn lands(folder: &Scratch, branch: &str) {
    let from = format!("refs/heads/{branch}");
    git(
        folder,
        &["-C", "origin", "update-ref", "refs/heads/main", &from],
    );
}

fn merges(Bench { folder, board }: &Bench, id: &str, branch: &str) {
    lands(folder, branch);
    folder.write("log.state", "MERGED");
    board.flow.delivery.refresh(&board.flow);
    assert!(card(board, id).is("column", "done"));
    assert!(!tree(board, id).exists());
    fs::remove_file(folder.0.join("log.state")).unwrap();
}

fn delivered(bench: &Bench) -> String {
    let id = built(&bench.folder, &bench.board);
    finishes(&bench.board, &id);
    merges(bench, &id, BRANCH);
    id
}

#[test]
fn a_message_in_review_goes_to_development_and_comes_back_when_the_agent_ends() {
    let bench = bench("back-review");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    let before = told(board, &id, "print");
    tells(board, &id, "mend api");
    let back = rests(board, &id);
    assert!(back.is("column", "review"));
    assert_ne!(told(board, &id, "print"), before);
    assert_eq!((openings(&back.0), creations(folder)), (0, 0));
    tells(board, &id, "/model b:two");
    let still = rests(board, &id);
    assert_eq!(stays(&still), stays(&back));
}

#[test]
fn a_turn_that_fails_leaves_the_task_in_development_and_the_next_message_finishes_it() {
    let bench = bench("back-failed");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    board.flow.runner.halt(&id);
    tells(board, &id, "zzz");
    until(board, &id, |card| text(card, "column") == "working");
    waited(|| alive(board, &id).is_some());
    let pid = alive(board, &id).unwrap().to_string();
    programs().run(&["kill", "-KILL", &pid], &folder.0);
    until(board, &id, |card| text(card, "state") == "failed");
    assert!(rests(board, &id).is("column", "working"));
    tells(board, &id, "go on");
    assert!(rests(board, &id).is("column", "review"));
}

#[test]
fn a_message_with_an_open_pull_request_updates_that_one() {
    let bench = bench("back-open");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    finishes(board, &id);
    for from in ["review", "done"] {
        board
            .flow
            .store
            .change(&id, |card| card.say("column", from));
        let _ = fs::remove_file(folder.0.join("log.go"));
        tells(board, &id, "dawdle");
        until(board, &id, |card| {
            text(card, "column") == "working" && text(card, "state") == "running"
        });
        fs::write(tree(board, &id).join("late.ts"), from).unwrap();
        folder.write("log.go", "");
        let back = rests(board, &id);
        assert!(back.is("column", "review"), "{from}");
        assert_eq!((openings(&back.0), creations(folder)), (1, 1));
        let pushed = format!("{BRANCH}:late.ts");
        assert_eq!(git(folder, &["-C", "origin", "show", &pushed]), from);
    }
}

#[test]
fn resolving_a_conflict_brings_the_task_back_to_its_review() {
    let bench = bench("back-fix");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = built(folder, board);
    finishes(board, &id);
    folder.write("log.mergeable", "CONFLICTING");
    board.flow.delivery.looked(&board.flow, &card(board, &id));
    let line = format!("POST /api/cards/{id}/fix");
    assert_eq!(
        call(board, &admin(), (&line, r#"{"what":"conflict"}"#)).0,
        200
    );
    waited(|| folder.read("log").contains("git merge origin/main"));
    let back = rests(board, &id);
    assert!(back.is("column", "review"));
}

#[test]
fn a_message_after_the_merge_starts_a_new_branch_and_a_second_pull_request_after_its_review() {
    let bench = bench("back-merged");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = delivered(&bench);
    folder.write("log", "");
    tells(board, &id, "mend api");
    waited(|| board.working() == 0 && !told(board, &id, "print").is_empty());
    let back = card(board, &id);
    let second = format!("{BRANCH}-2");
    assert!(back.is("column", "review") && back.is("branch", &second));
    assert!(told(board, &id, "done").is_empty());
    assert_eq!(back.0.get("pull"), Some(&Value::Null));
    assert_eq!(creations(folder), 0);
    let log = folder.read("log");
    assert!(log.contains("already merged") && log.contains(&second));
    let note = format!("Branch {second} from origin/main in api");
    let shown = until(board, &id, |_| true);
    let lap = list(&shown, "items").iter();
    let mut lap = lap.filter(|item| text(item, "id") == text(&shown, "lap"));
    assert_eq!(lap.next().map(|item| text(item, "text")), Some(&*note));
    let inside = tree(board, &id);
    let show = |what: &str| git(folder, &["-C", inside.to_str().unwrap(), "show", what]);
    assert_eq!(
        (show("HEAD:a.ts"), show("HEAD~1:a.ts")),
        ("three".into(), "two".into())
    );
    let done = Card(finishes(board, &id));
    assert_eq!((openings(&done.0), creations(folder)), (2, 1));
    assert_eq!(number(&done), 2.0);
    merges(&bench, &id, &second);
    tells(board, &id, "zzz");
    until(board, &id, |card| text(card, "column") == "working");
    assert!(card(board, &id).is("branch", &format!("{BRANCH}-3")));
}

#[test]
fn a_question_after_the_merge_gives_the_delivery_back_as_it_was() {
    let bench = bench("back-asked");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = delivered(&bench);
    let before = card(board, &id);
    tells(board, &id, "go on");
    let back = rests(board, &id);
    assert_eq!(stays(&back), stays(&before));
    for name in ["column", "branch", "pull", "added", "removed", "gate"] {
        let read = |card: &Card| card.0.get(name).map(Value::to_json);
        assert_eq!(read(&back), read(&before), "{name}");
    }
    assert!(back.is("column", "done") && !tree(board, &id).exists());
    assert_eq!((openings(&back.0), creations(folder)), (1, 1));
    folder.write("log.go", "");
    tells(board, &id, "/dawdle");
    waited(|| folder.read("log").contains("/dawdle"));
    waited(|| !tree(board, &id).exists());
    let after = rests(board, &id);
    assert!(after.is("column", "done") && after.is("branch", BRANCH));
    assert_eq!(number(&after), 1.0);
}

#[test]
fn moving_it_to_done_by_hand_before_anything_changed_gives_the_delivery_back_too() {
    let bench = bench("back-moved");
    let board = &bench.board;
    let id = delivered(&bench);
    tells(board, &id, "zzz");
    until(board, &id, |card| text(card, "column") == "working");
    waited(|| alive(board, &id).is_some());
    let line = format!("POST /api/cards/{id}/move");
    let body = r#"{"column":"done","stop":true}"#;
    assert_eq!(call(board, &admin(), (&line, body)).0, 200);
    let back = rests(board, &id);
    assert!(back.is("column", "done") && back.is("branch", BRANCH));
    assert_eq!(number(&back), 1.0);
    assert!(!tree(board, &id).exists());
}

#[test]
fn work_left_in_the_folder_of_a_merged_task_goes_along_to_the_new_branch() {
    for left in ["uncommitted", "unpushed"] {
        let Bench { folder, board } = bench(&format!("back-{left}"));
        let (board, id, tree) = shipped(&folder, &board, left);
        lands(&folder, BRANCH);
        tells(&board, &id, "mend api");
        waited(|| board.working() == 0 && !told(&board, &id, "print").is_empty());
        let back = card(&board, &id);
        assert!(back.is("column", "review"), "{left}");
        assert!(back.is("branch", &format!("{BRANCH}-2")), "{left}");
        assert_eq!(fs::read_to_string(tree.join("late.ts")).unwrap(), "late\n");
        assert_eq!(fs::read_to_string(tree.join("a.ts")).unwrap(), "three\n");
        board.stop();
    }
}

#[test]
fn work_that_does_not_fit_the_updated_base_is_told_and_never_thrown_away() {
    for left in ["uncommitted", "unpushed"] {
        let Bench { folder, board } = bench(&format!("back-clash-{left}"));
        let (board, id, tree) = shipped(&folder, &board, left);
        repository(&folder.0.join("other"));
        for line in [
            &["-C", "other", "fetch", "-q", "../origin", BRANCH][..],
            &["-C", "other", "reset", "-q", "--hard", "FETCH_HEAD"],
        ] {
            git(&folder, line);
        }
        folder.write("other/late.ts", "theirs\n");
        for line in [
            &["-C", "other", "add", "late.ts"][..],
            &["-C", "other", "commit", "-q", "-m", "theirs"],
            &["-C", "other", "push", "-q", "-f", "../origin", "HEAD:main"],
        ] {
            git(&folder, line);
        }
        let inside = tree.to_str().unwrap();
        let head = git(&folder, &["-C", inside, "rev-parse", "HEAD"]);
        tells(&board, &id, "mend api");
        until(&board, &id, |card| text(card, "state") == "failed");
        let back = rests(&board, &id);
        let error = back.items().last().unwrap();
        assert!(text(error, "text").contains("git "), "{}", error.to_json());
        assert!(back.is("column", "done") && back.is("branch", BRANCH));
        assert_eq!(fs::read_to_string(tree.join("late.ts")).unwrap(), "late\n");
        assert_eq!(git(&folder, &["-C", inside, "rev-parse", "HEAD"]), head);
        let named = git(
            &folder,
            &["-C", inside, "rev-parse", "--abbrev-ref", "HEAD"],
        );
        assert_eq!(named, BRANCH);
        board.stop();
    }
}

fn halfway(Bench { folder, board }: &Bench) -> String {
    repository(&folder.0.join("repos/web"));
    git(folder, &["clone", "-q", "--bare", "repos/web", "other"]);
    let origin = folder.0.join("other").to_string_lossy().into_owned();
    git(
        folder,
        &["-C", "repos/web", "remote", "add", "origin", &origin],
    );
    git(folder, &["-C", "repos/web", "fetch", "-q", "origin"]);
    let id = built(folder, board);
    let root = PathBuf::from(card(board, &id).text("worktree"));
    for name in ["api", "web"] {
        fs::write(root.join(name).join("both.ts"), "both\n").unwrap();
    }
    tells(board, &id, "go on");
    rests(board, &id);
    finishes(board, &id);
    lands(folder, BRANCH);
    board.flow.store.change(&id, |card| {
        let mut trees = trees_of(card);
        let mut pull = trees[0].get("pull").unwrap().clone();
        set(&mut pull, "state", string("MERGED"));
        set(&mut trees[0], "pull", pull);
        card.set("trees", Value::Array(trees));
    });
    id
}

fn states(card: &Card) -> Vec<String> {
    let state = |tree: &Value| {
        tree.get("pull")
            .map_or("", |pull| text(pull, "state"))
            .to_string()
    };
    list(&card.0, "trees").iter().map(state).collect()
}

#[test]
fn only_the_repository_already_merged_starts_over_and_its_new_changes_wait_to_be_opened() {
    let bench = bench("back-halfway");
    let (board, folder) = (&bench.board, &bench.folder);
    let id = halfway(&bench);
    assert_eq!(creations(folder), 2);
    tells(board, &id, "go on");
    let back = rests(board, &id);
    assert!(back.is("column", "review"));
    assert_eq!(states(&back), ["MERGED", "OPEN"]);
    assert_eq!(told(board, &id, "failed"), "");
    tells(board, &id, "mend api");
    let back = rests(board, &id);
    assert!(back.is("column", "review"));
    assert_eq!(states(&back), ["", "OPEN"]);
    assert_eq!(told(board, &id, "failed"), crate::concluding::MISSING);
    assert_eq!(creations(folder), 2);
    let line = format!("POST /api/cards/{id}/deliver");
    assert_eq!(call(board, &admin(), (&line, "{}")).0, 200);
    assert_eq!(states(&rests(board, &id)), ["OPEN", "OPEN"]);
}
