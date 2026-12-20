use super::{looked, within};
use crate::machine::Programs;
use crate::testing::{Scratch, programs, repository};
use crate::value::{holds, list, text};
use json::Value;

#[test]
fn a_folder_tells_what_it_is_and_where_its_repository_lives() {
    let root = Scratch::new("looked");
    repository(&root.0.join("api"));
    let add = ["git", "remote", "add", "origin", "git@GitHub.com:a/b.git"];
    programs().run(&add, &root.0.join("api"));
    let told = |path: String| looked(&programs(), &path).to_json();
    let whole = told(root.text());
    assert!(
        whole.ends_with(r#""exists":true,"git":false,"host":"","name":"","repos":1}"#),
        "{whole}"
    );
    let api = told(format!("{}/api", root.text()));
    assert!(
        api.ends_with(r#""git":true,"host":"github.com","name":"a/b","repos":1}"#),
        "{api}"
    );
    assert!(told("nowhere".to_string()).contains(r#""exists":false"#));
}

#[test]
fn a_folder_lists_the_visible_folders_inside_it_and_marks_the_repositories() {
    let root = Scratch::new("within");
    repository(&root.0.join("api"));
    for name in ["Zoo/inner", ".hidden"] {
        std::fs::create_dir_all(root.0.join(name)).unwrap();
    }
    root.write("file.txt", "x");
    let held = Programs::new(vec![("HOME".to_string(), root.text())]);
    let whole = within(&held, "").unwrap();
    assert_eq!(text(&whole, "path"), root.text());
    let folders = list(&whole, "folders").iter();
    let folders: Vec<(&str, bool)> = folders
        .map(|each| (text(each, "name"), holds(each.get("git"))))
        .collect();
    assert_eq!(folders, [("api", true), ("Zoo", false)]);
    let zoo = within(&held, "~/Zoo/../Zoo").unwrap();
    assert_eq!(text(&zoo, "parent"), root.text());
    assert!(within(&held, "Zoo").is_err() && within(&held, "~/file.txt").is_err());
    assert_eq!(
        within(&held, "/").unwrap().get("parent"),
        Some(&Value::Null)
    );
}
