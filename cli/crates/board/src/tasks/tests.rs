use super::{changes, drop_trees, files, open, since, snapshot, trees_of};
use crate::card::Card;
use crate::projects::checked;
use crate::testing::{Scratch, parsed, programs, repository};
use crate::value::{string, text};

fn opened(card: &mut Card, fields: Vec<(&'static str, json::Value)>) {
    for (name, value) in fields {
        card.set(name, value);
    }
}

#[test]
fn a_task_holds_one_worktree_per_repository_and_names_it_in_each_path() {
    let root = Scratch::new("task");
    let programs = programs();
    repository(&root.0.join("repos/api"));
    repository(&root.0.join("repos/web"));
    let body = format!(r#"{{"name":"Shop","folders":["{}/repos"]}}"#, root.text());
    let project = checked(&programs, &parsed(&body), ("p", None)).unwrap();
    let mut card = Card::blank("abcdef-1", vec![("title", string("Free shipping"))]);
    let repos = project.repositories();
    let made = open(&programs, &card, (&repos, &root.0.join("data"))).unwrap();
    opened(&mut card, made);
    let names: Vec<String> = trees_of(&card)
        .iter()
        .map(|tree| text(tree, "name").to_string())
        .collect();
    assert_eq!(names, ["api", "web"]);
    assert!(card.is("branch", "task/task-abcdef-free-shipping"));
    let before = snapshot(&programs, &card, "t1").unwrap();
    root.write("data/tasks/task-abcdef/web/a.ts", "two\n");
    root.write("data/tasks/task-abcdef/api/b.ts", "new\n");
    let diff = changes(&programs, &card);
    assert!(diff.contains("+++ b/web/a.ts") && diff.contains("+++ b/api/b.ts"));
    let mut listed = files(&programs, &card);
    listed.sort();
    assert_eq!(listed, ["api/a.ts", "api/b.ts", "web/a.ts"]);
    let found = since(&programs, &card, (&before, "t2")).unwrap();
    let paths: Vec<&str> = found.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["api/b.ts", "web/a.ts"]);
    drop_trees(&programs, &card);
    assert!(!root.0.join("data/tasks/task-abcdef").exists());
}

#[test]
fn a_task_without_a_project_works_in_a_folder_of_its_own_that_goes_with_it() {
    let data = Scratch::new("loose");
    let programs = programs();
    let mut card = Card::blank("abcdef-2", vec![("title", string("Compare the bills"))]);
    let made = open(&programs, &card, (&[], &data.0)).unwrap();
    opened(&mut card, made);
    assert!(trees_of(&card).is_empty());
    data.write("tasks/task-abcdef/notes.md", "draft");
    assert_eq!(changes(&programs, &card), "");
    drop_trees(&programs, &card);
    assert!(!data.0.join("tasks/task-abcdef").exists());
}

#[test]
fn a_task_from_before_projects_still_has_its_one_worktree() {
    let mut card = Card::blank(
        "c",
        vec![("worktree", string("/w")), ("repo", string("/r"))],
    );
    assert_eq!(text(&trees_of(&card)[0], "path"), "/w");
    card.say("worktree", "");
    assert!(trees_of(&card).is_empty());
}

#[test]
fn an_issue_imported_with_an_own_account_never_shares_a_folder() {
    let root = Scratch::new("own-issue");
    let folder = |id: &str, account: &str| {
        let fields = vec![("key", string("A-1")), ("account", string(account))];
        let made = open(&programs(), &Card::blank(id, fields), (&[], &root.0)).unwrap();
        let at = made.into_iter().find(|(name, _)| *name == "worktree");
        at.unwrap().1.as_str().unwrap().to_string()
    };
    assert!(folder("aaaaaa-1", "").ends_with("/tasks/A-1"));
    assert!(folder("aaaaaa-1", "ana").ends_with("/tasks/A-1-aaaaaa"));
    assert!(folder("bbbbbb-1", "bia").ends_with("/tasks/A-1-bbbbbb"));
}
