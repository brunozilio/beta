use super::{IDLE, scarce};
use crate::Board;
use crate::board::Asked;
use crate::card::Card;
use crate::lanes::tests::{at, call, card, is, opened, task, until, who};
use crate::machine::now;
use crate::testing::{Scratch, programs, repository};
use crate::usage::{Contained, Gauges, Glance, Share};
use crate::value::{figure, holds, object, string};
use access::Role;
use json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const GIGA: u64 = 1024 * 1024 * 1024;
const SIGNED: &str = "Signature: 8a477f597d28d172789f06886806bc55\n";

struct Disk(AtomicU64);

impl Gauges for Disk {
    fn glance(&self) -> Glance {
        Glance {
            memory: Ok((1, 2)),
            ticks: Ok((1, 2)),
            cores: 1,
        }
    }

    fn disk(&self) -> Result<Share, String> {
        Ok((self.0.load(Ordering::SeqCst) * GIGA, 100 * GIGA))
    }

    fn containers(&self) -> Result<Vec<Contained>, String> {
        Ok(Vec::new())
    }
}

fn git(line: &[&str], path: &Path) {
    let ran = programs().run(line, path);
    assert!(ran.ok, "{line:?} {}", ran.err);
}

fn tree(folder: &Scratch, id: &str) -> PathBuf {
    let repo = folder.0.join("shop");
    if !repo.exists() {
        repository(&repo);
        fs::write(repo.join(".gitignore"), "target\n").unwrap();
        git(&["git", "add", ".gitignore"], &repo);
        git(&["git", "commit", "--quiet", "-m", "ignore"], &repo);
    }
    let at = folder.0.join(format!("home/board/tasks/{id}/shop"));
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    let text = at.to_string_lossy().into_owned();
    git(
        &["git", "worktree", "add", "--quiet", "-b", id, &text],
        &repo,
    );
    fs::create_dir_all(at.join("target/debug")).unwrap();
    fs::write(at.join("target/CACHEDIR.TAG"), SIGNED).unwrap();
    at
}

fn held(folder: &Scratch, board: &Board, id: &str, more: Vec<(&str, Value)>) -> PathBuf {
    let at = tree(folder, id);
    let text = |path: &Path| string(path.to_string_lossy());
    let merged = more.iter().any(|(name, _)| *name == "merged");
    let pull = match merged {
        true => object(vec![("state", string("MERGED")), ("number", figure(7))]),
        false => Value::Null,
    };
    let own = object(vec![
        ("name", string("shop")),
        ("repo", text(&folder.0.join("shop"))),
        ("path", text(&at)),
        ("branch", string(id)),
        ("pull", pull),
    ]);
    let mut fields = vec![
        ("column", string("review")),
        ("worktree", text(at.parent().unwrap())),
        ("trees", Value::Array(vec![own])),
        ("updatedAt", figure(now() - IDLE - 1_000)),
    ];
    fields.extend(more);
    board.flow.store.add(Card::blank(id, fields), false);
    at
}

fn job() -> (&'static str, Value) {
    let job = object(vec![("id", string("b")), ("state", string("running"))]);
    ("jobs", Value::Array(vec![job]))
}

#[test]
fn space_is_short_below_a_tenth_of_the_disk_and_enough_again_only_a_little_above_it() {
    let disk = |used: u64, total: u64| (used * GIGA, total * GIGA);
    assert!(scarce(disk(53, 58), false) && !scarce(disk(52, 58), false));
    assert!(scarce(disk(51, 58), true) && !scarce(disk(50, 58), true));
    assert!(scarce(disk(991, 1000), false) && !scarce(disk(985, 1000), true));
    assert!(scarce(disk(9, 10), false) && !scarce((0, 0), true));
}

#[test]
fn an_idle_task_loses_its_build_after_hours_and_one_with_anything_going_on_keeps_it() {
    let folder = Scratch::new("tidy-idle");
    let board = opened(&folder);
    let gone = held(&folder, &board, "old", Vec::new());
    let begun = object(vec![("lane", string("working"))]);
    let opinion = object(vec![("state", string("running"))]);
    let lane = object(vec![
        ("name", string("working")),
        ("at", figure(1)),
        ("after", figure(u64::MAX / 4096)),
    ]);
    let kept = [
        ("recent", ("updatedAt", figure(now()))),
        ("running", ("state", string("running"))),
        ("asking", ("state", string("waiting"))),
        ("job", job()),
        ("starting", ("starting", begun)),
        ("reading", ("opinion", opinion)),
        ("queued", ("lane", lane)),
    ]
    .map(|(id, field)| held(&folder, &board, id, vec![field]));
    board.flow.tidied(false);
    assert!(!gone.join("target").exists() && gone.join("a.ts").exists());
    for at in &kept {
        assert!(at.join("target/debug").exists(), "{}", at.display());
    }
    assert!(folder.read("acts").contains("server build clear"));
    board.flow.tidy.gauged(Arc::new(Disk(AtomicU64::new(95))));
    board.flow.tidied(true);
    let left: Vec<bool> = kept.iter().map(|at| at.join("target").exists()).collect();
    assert_eq!(left, [false, true, true, true, true, true, false]);
}

#[test]
fn a_task_that_starts_after_its_build_was_found_keeps_it() {
    let folder = Scratch::new("tidy-race");
    let board = opened(&folder);
    let at = held(&folder, &board, "race", Vec::new());
    let flow = board.flow.clone();
    let started = board.flow.lanes.still(|| {
        let tidying = std::thread::spawn(move || flow.unbuilt("race", true));
        std::thread::sleep(Duration::from_millis(400));
        assert!(!tidying.is_finished() && at.join("target").exists());
        let begun = object(vec![("lane", string("working"))]);
        board
            .flow
            .store
            .edit("race", |card| card.set("starting", begun));
        tidying
    });
    assert!(!started.join().unwrap());
    let path = folder.0.join("home/board/tasks/race/shop/target/debug");
    assert!(path.exists());
}

#[test]
fn a_delivered_task_loses_its_build_at_once_and_its_folder_once_nothing_in_it_is_unsent() {
    let folder = Scratch::new("tidy-shipped");
    let board = opened(&folder);
    let shipped = || {
        vec![
            ("column", string("done")),
            ("merged", Value::Bool(true)),
            ("updatedAt", figure(now())),
        ]
    };
    let unsent = held(&folder, &board, "unsent", shipped());
    fs::write(unsent.join("mine.txt"), "not sent").unwrap();
    let level = held(&folder, &board, "level", shipped());
    git(
        &["git", "commit", "--quiet", "--allow-empty", "-m", "later"],
        &level,
    );
    board.flow.tidied(false);
    assert!(!unsent.join("target").exists() && !level.join("target").exists());
    assert!(unsent.join("mine.txt").exists() && level.join("a.ts").exists());
    let head = "refs/remotes/origin/level";
    git(&["git", "update-ref", head, "HEAD"], &level);
    board.flow.tidied(false);
    assert!(level.exists(), "looked at a moment ago");
    board
        .flow
        .store
        .changed(("level", true), |card| card.say("state", "idle"));
    board.flow.tidied(false);
    assert!(!level.exists() && unsent.join("mine.txt").exists());
}

#[test]
fn a_short_disk_holds_the_queue_clears_idle_builds_and_lets_it_go_by_itself() {
    let folder = Scratch::new("tidy-floor");
    let board = opened(&folder);
    let disk = Arc::new(Disk(AtomicU64::new(95)));
    let idle = held(&folder, &board, "idle", vec![("updatedAt", figure(now()))]);
    board.gauged(disk.clone());
    let id = task(&board, "hold");
    let waits = until(&board, &id, at(1));
    let lane = waits.get("lane").unwrap();
    assert!(holds(lane.get("full")));
    let start = Instant::now();
    while idle.join("target").exists() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
    let told = call(&board, "GET /api/server/usage", "");
    assert!(holds(told.get("disk").unwrap().get("low")));
    disk.0.store(50, Ordering::SeqCst);
    until(&board, &id, is("running"));
    assert!(card(&board, &id).get("lane") == Some(&Value::Null));
    let asked = Asked {
        method: "GET",
        path: "/api/server/usage",
        query: "",
        body: b"",
    };
    let told = board.answer(&asked, &who("ana", Role::Admin));
    assert!(!String::from_utf8(told.body).unwrap().contains("\"low\""));
}
