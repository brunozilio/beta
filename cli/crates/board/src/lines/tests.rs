use super::{MOST, range};
use crate::card::Card;
use crate::testing::{Scratch, programs, repository};
use crate::value::{list, string, text, whole};
use json::Value;
use std::fs;

fn task(root: &Scratch) -> Card {
    let repo = root.0.join("repo");
    repository(&repo);
    let numbered: String = (1..=50).map(|line| format!("line {line}\n")).collect();
    fs::write(repo.join("long.ts"), &numbered).unwrap();
    let programs = programs();
    for line in [
        &["git", "add", "long.ts"][..],
        &["git", "commit", "-qm", "long"],
    ] {
        assert!(programs.run(line, &repo).ok);
    }
    let base = programs.run(&["git", "rev-parse", "HEAD"], &repo).out;
    let mut card = Card::blank("lines-1", vec![("title", string("Lines"))]);
    card.set("worktree", string(repo.to_string_lossy()));
    card.set("base", string(base.trim()));
    card
}

fn asked(card: &Card, query: &str) -> Result<Value, String> {
    range(&programs(), card, query)
}

fn said(answer: &Value) -> Vec<String> {
    let lines = list(answer, "lines").iter();
    lines
        .map(|line| line.as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn a_range_of_the_worktree_file_comes_with_how_many_lines_it_has() {
    let root = Scratch::new("lines");
    let card = task(&root);
    let found = asked(&card, "path=long.ts&from=11&count=3").unwrap();
    assert_eq!(said(&found), ["line 11", "line 12", "line 13"]);
    assert_eq!(whole(&found, "total"), Some(50));
    assert_eq!(text(&found, "side"), "new");
    let end = asked(&card, "path=long.ts&from=49&count=20").unwrap();
    assert_eq!(said(&end), ["line 49", "line 50"]);
    let past = asked(&card, "path=long.ts&from=80&count=5").unwrap();
    assert!(said(&past).is_empty());
    let counted = asked(&card, "path=long.ts&count=0").unwrap();
    assert!(said(&counted).is_empty());
    assert_eq!(whole(&counted, "total"), Some(50));
}

#[test]
fn the_old_side_reads_the_file_as_the_task_started_while_the_new_side_reads_it_now() {
    let root = Scratch::new("lines");
    let card = task(&root);
    root.write("repo/long.ts", "changed\n");
    root.write("repo/fresh.ts", "brand new\n");
    let old = asked(&card, "path=long.ts&side=old&from=1&count=2").unwrap();
    assert_eq!(said(&old), ["line 1", "line 2"]);
    let new = asked(&card, "path=long.ts&side=new&from=1&count=2").unwrap();
    assert_eq!(said(&new), ["changed"]);
    assert_eq!(said(&asked(&card, "path=fresh.ts").unwrap()), ["brand new"]);
    assert!(asked(&card, "path=fresh.ts&side=old").is_err());
}

#[test]
fn a_path_that_leaves_the_worktree_or_reaches_git_or_the_agents_folder_is_refused() {
    let root = Scratch::new("lines");
    let card = task(&root);
    root.write("secret.txt", "outside\n");
    root.write("repo/.agents/notes.md", "kept\n");
    for path in [
        "../secret.txt",
        "%2E%2E/secret.txt",
        "./long.ts",
        "/etc/passwd",
        &format!("{}/secret.txt", root.text()),
        ".git/config",
        ".agents/notes.md",
        "a.ts/",
        "a.ts%00",
        "",
    ] {
        let found = asked(&card, &format!("path={path}"));
        assert!(found.is_err(), "{path} was read");
    }
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_worktree_or_to_an_ignored_file_is_refused() {
    let root = Scratch::new("lines");
    let card = task(&root);
    root.write("secret.txt", "outside\n");
    root.write("repo/.gitignore", ".env\n");
    root.write("repo/.env", "TOKEN=1\n");
    let repo = root.0.join("repo");
    std::os::unix::fs::symlink(root.0.join("secret.txt"), repo.join("away.ts")).unwrap();
    std::os::unix::fs::symlink(repo.join(".env"), repo.join("env.ts")).unwrap();
    assert!(asked(&card, "path=away.ts").is_err());
    assert!(asked(&card, "path=env.ts").is_err());
    assert!(asked(&card, "path=.env").is_err());
}

#[test]
fn a_range_is_bounded_and_its_numbers_are_checked() {
    let root = Scratch::new("lines");
    let card = task(&root);
    let too_many = format!("path=long.ts&count={}", MOST + 1);
    assert!(asked(&card, &too_many).is_err());
    assert!(asked(&card, "path=long.ts&from=0").is_err());
    assert!(asked(&card, "path=long.ts&from=-3").is_err());
    assert!(asked(&card, "path=long.ts&side=both").is_err());
    assert!(asked(&card, &format!("path=long.ts&count={MOST}")).is_ok());
}

#[test]
fn a_task_with_several_repositories_reads_each_by_the_folder_in_its_path() {
    let root = Scratch::new("lines");
    let programs = programs();
    for name in ["api", "web"] {
        repository(&root.0.join(format!("task/{name}")));
    }
    root.write("task/web/a.ts", "web side\n");
    let tree = |name: &str| {
        let path = root.0.join(format!("task/{name}"));
        let base = programs.run(&["git", "rev-parse", "HEAD"], &path).out;
        json::parse(&format!(
            r#"{{"name":"{name}","path":"{}","base":"{}"}}"#,
            path.display(),
            base.trim()
        ))
        .unwrap()
    };
    let mut card = Card::blank("lines-2", vec![("title", string("Two"))]);
    card.set("worktree", string(root.0.join("task").to_string_lossy()));
    card.set("trees", Value::Array(vec![tree("api"), tree("web")]));
    assert_eq!(said(&asked(&card, "path=web/a.ts").unwrap()), ["web side"]);
    assert_eq!(said(&asked(&card, "path=api/a.ts").unwrap()), ["one"]);
    assert_eq!(
        said(&asked(&card, "path=web/a.ts&side=old").unwrap()),
        ["one"]
    );
    assert!(asked(&card, "path=a.ts").is_err());
    assert!(asked(&card, "path=api/../web/a.ts").is_err());
}

#[test]
fn every_role_that_may_read_the_diff_may_read_the_lines_around_it() {
    use crate::people::Person;
    use access::Role;
    for role in [Role::Viewer, Role::Approver, Role::Operator, Role::Admin] {
        let person = Person {
            id: "p".to_string(),
            name: "p".to_string(),
            role,
            alone: false,
        };
        assert!(person.may("GET /api/cards/:id/lines"));
        assert_eq!(
            person.may("GET /api/cards/:id/lines"),
            person.may("GET /api/cards/:id/diff")
        );
    }
}
