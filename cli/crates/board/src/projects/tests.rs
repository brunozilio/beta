use super::{Projects, checked};
use crate::notes::listed;
use crate::testing::{Scratch, parsed, programs, repository};

#[test]
fn a_project_needs_a_name_and_folders_that_exist_and_keys_are_kept_upper_case() {
    let folder = Scratch::new("project");
    let path = folder.text();
    let asked = |body: String| checked(&programs(), &parsed(&body), ("p", None));
    let refused = |body: String| asked(body).unwrap_err();
    let one = |path: &str| format!(r#"{{"name":"Shop","folders":["{path}"]}}"#);
    assert_eq!(
        refused(format!(r#"{{"name":"","folders":["{path}"]}}"#)),
        "name the project"
    );
    assert!(refused(one("relative/path")).contains("absolute path"));
    assert!(refused(one(&format!("{path}/missing"))).contains("not a folder"));
    let bad = format!(r#"{{"name":"S","folders":["{path}"],"jira":"bad key!"}}"#);
    assert!(refused(bad).contains("Jira space"));
    let body =
        format!(r#"{{"name":"Shop","folders":["{path}","{path}/"],"jira":"shop","zephyr":"qa"}}"#);
    let project = asked(body).unwrap();
    assert_eq!(project.folders(), [path.as_str()]);
    assert_eq!(
        (project.text("jira"), project.text("zephyr")),
        ("SHOP", "QA")
    );
}

#[test]
fn a_change_keeps_what_it_does_not_name_and_fields_it_does_not_know() {
    let folder = Scratch::new("kept");
    folder.write(
        "projects.json",
        &format!(
            r#"[{{"id":"p","name":"Shop","folders":["{}"],"context":"c","createdAt":5,"later":1}}]"#,
            folder.text()
        ),
    );
    let projects = Projects::open(&folder.0).unwrap();
    let before = projects.get("p").unwrap();
    let body = parsed(r#"{"name":"Store"}"#);
    let after = checked(&programs(), &body, ("x", Some(&before))).unwrap();
    projects.put(after).unwrap();
    let saved = Projects::open(&folder.0).unwrap().get("p").unwrap();
    assert_eq!((saved.text("name"), saved.text("context")), ("Store", "c"));
    assert_eq!(saved.0.get("later"), Some(&json::Value::Number(1.0)));
    assert_eq!(saved.0.get("createdAt"), Some(&json::Value::Number(5.0)));
}

#[test]
fn a_folder_is_a_repository_itself_or_holds_repositories_one_level_down() {
    let root = Scratch::new("repos");
    for name in ["api", "group/web", "group/mobile"] {
        repository(&root.0.join(name));
    }
    let body = format!(
        r#"{{"name":"Shop","folders":["{0}/api","{0}/group"]}}"#,
        root.text()
    );
    let project = checked(&programs(), &parsed(&body), ("p", None)).unwrap();
    let names: Vec<String> = project
        .repositories()
        .into_iter()
        .map(|repo| repo.name)
        .collect();
    assert_eq!(names, ["api", "mobile", "web"]);
}

#[test]
fn the_notes_agents_left_in_the_context_are_kept_apart_once_and_stay_through_an_edit() {
    let folder = Scratch::new("noted");
    let context = r"Prod is in eu-west-1\n- Noted by an earlier agent: uses sh";
    let path = folder.text();
    folder.write(
        "projects.json",
        &format!(r#"[{{"id":"p","name":"Shop","folders":["{path}"],"context":"{context}"}}]"#),
    );
    let projects = Projects::open(&folder.0).unwrap();
    let project = projects.get("p").unwrap();
    assert_eq!(project.text("context"), "Prod is in eu-west-1");
    assert_eq!(listed(&project), "1. uses sh");
    assert!(!folder.read("projects.json").contains("Noted by"));
    let stale = parsed(&format!(r#"{{"context":"{context}"}}"#));
    let edited = checked(&programs(), &stale, ("x", Some(&project))).unwrap();
    assert_eq!(edited.text("context"), "Prod is in eu-west-1");
    assert_eq!(listed(&edited), "1. uses sh");
}
