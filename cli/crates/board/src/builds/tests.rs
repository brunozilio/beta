use super::{emptied, found, taken};
use crate::card::Card;
use crate::testing::{Scratch, programs, repository};
use crate::value::{object, string};
use json::Value;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

pub(crate) const SIGNED: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# made by a build\n";

struct Place {
    scratch: Scratch,
    tasks: PathBuf,
    tree: PathBuf,
    card: Card,
}

fn place(ignored: &str) -> Place {
    let scratch = Scratch::new("builds");
    let repo = scratch.0.join("shop");
    repository(&repo);
    let tasks = scratch.0.join("data/tasks");
    let tree = tasks.join("task-a/shop");
    fs::create_dir_all(tree.parent().unwrap()).unwrap();
    let text = tree.to_string_lossy().into_owned();
    let added = ["git", "worktree", "add", "--quiet", "-b", "task", &text];
    assert!(programs().run(&added, &repo).ok);
    fs::write(tree.join(".gitignore"), ignored).unwrap();
    let own = object(vec![
        ("name", string("shop")),
        ("repo", string(repo.to_string_lossy())),
        ("path", string(&text)),
    ]);
    let mut card = Card::blank("a", Vec::new());
    card.say("worktree", &tree.parent().unwrap().to_string_lossy());
    card.set("trees", Value::Array(vec![own]));
    Place {
        scratch,
        tasks,
        tree,
        card,
    }
}

fn built(at: &Path) {
    fs::create_dir_all(at.join("debug")).unwrap();
    fs::write(at.join("CACHEDIR.TAG"), SIGNED).unwrap();
    fs::write(at.join("debug/out"), "big").unwrap();
}

impl Place {
    fn found(&self) -> Vec<PathBuf> {
        found(&programs(), &self.card, &self.tasks)
    }

    fn data(&self) -> PathBuf {
        self.scratch.0.join("data")
    }
}

#[test]
fn what_git_ignores_and_a_build_signed_is_found_at_any_depth_and_goes_whole() {
    let place = place("target\n");
    built(&place.tree.join("target"));
    built(&place.tree.join("local/apple/target"));
    let mut all = place.found();
    all.sort();
    let wanted = ["local/apple/target", "target"].map(|name| place.tree.join(name));
    assert_eq!(all, wanted);
    assert_eq!(
        taken(&place.data(), &place.tasks, (&wanted[1], "one")),
        Some(true)
    );
    assert!(!wanted[1].exists() && wanted[0].exists());
    emptied(&place.data());
    let left = fs::read_dir(place.data().join("spent")).unwrap().count();
    assert_eq!(left, 0);
    assert!(place.tree.join("a.ts").exists() && place.tree.join(".gitignore").exists());
}

#[test]
fn what_is_ignored_without_the_sign_or_signed_without_being_ignored_stays() {
    let place = place("out\nnotes\nfake\n");
    fs::create_dir_all(place.tree.join("notes")).unwrap();
    fs::write(place.tree.join("notes/plan.md"), "mine").unwrap();
    built(&place.tree.join("made"));
    built(&place.tree.join("fake"));
    fs::write(place.tree.join("fake/CACHEDIR.TAG"), "Signature: other").unwrap();
    assert_eq!(place.found(), Vec::<PathBuf>::new());
}

#[test]
fn a_build_folder_that_holds_a_tracked_file_or_a_repository_stays() {
    let place = place("target\nnested\n");
    built(&place.tree.join("target"));
    fs::write(place.tree.join("target/kept.txt"), "kept").unwrap();
    let added = ["git", "add", "--force", "target/kept.txt"];
    assert!(programs().run(&added, &place.tree).ok);
    repository(&place.tree.join("nested"));
    built(&place.tree.join("nested"));
    assert_eq!(place.found(), Vec::<PathBuf>::new());
}

#[test]
fn a_link_is_never_followed_nor_taken_even_when_it_comes_after_the_look() {
    let place = place("target\nlinked\nout\n");
    let outside = place.scratch.0.join("outside");
    built(&outside);
    symlink(&outside, place.tree.join("linked")).unwrap();
    symlink(&outside, place.tree.join("target")).unwrap();
    assert_eq!(place.found(), Vec::<PathBuf>::new());
    let at = place.tree.join("out/target");
    built(&at);
    let kept = place.scratch.0.join("moved");
    fs::rename(place.tree.join("out"), &kept).unwrap();
    symlink(&kept, place.tree.join("out")).unwrap();
    assert_eq!(
        taken(&place.data(), &place.tasks, (&at, "one")),
        Some(false),
        "a folder above became a link"
    );
    assert!(kept.join("target/debug/out").exists() && outside.join("debug/out").exists());
}

#[test]
fn nothing_outside_the_tasks_folder_is_looked_at_or_taken() {
    let mut place = place("target\n");
    let outside = place.scratch.0.join("elsewhere");
    repository(&outside);
    fs::write(outside.join(".gitignore"), "target\n").unwrap();
    built(&outside.join("target"));
    let own = object(vec![("path", string(outside.to_string_lossy()))]);
    place.card.set("trees", Value::Array(vec![own]));
    assert_eq!(place.found(), Vec::<PathBuf>::new());
    for path in [
        outside.join("target"),
        place.tasks.join("../../elsewhere/target"),
        place.tasks.clone(),
    ] {
        let told = taken(&place.data(), &place.tasks, (&path, "one"));
        assert_eq!(told, Some(false), "{}", path.display());
    }
    assert!(outside.join("target/debug/out").exists());
}
