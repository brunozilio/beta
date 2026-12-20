use super::{Projects, checked, kept, remembered};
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
fn the_agent_s_remember_lines_are_added_to_the_project_context_once() {
    let facts = remembered(
        "Done.\n\nremember: Staging runs in account 1234\n- Remember: Deploys go through ArgoCD\nnot a remember: line",
    );
    assert_eq!(
        facts,
        ["Staging runs in account 1234", "Deploys go through ArgoCD"]
    );
    let (context, _) = kept("Prod is in eu-west-1", &facts);
    assert_eq!(
        context,
        "Prod is in eu-west-1\n- Noted by an earlier agent: Staging runs in account 1234\n- Noted by an earlier agent: Deploys go through ArgoCD"
    );
    assert!(kept(&context, &facts).1.is_empty());
}

#[test]
fn remembered_lines_never_grow_the_context_past_its_limit() {
    let context = "x".repeat(19_900);
    let facts: Vec<String> = (0..5)
        .map(|n| format!("fact {n} {}", "y".repeat(40)))
        .collect();
    let (whole, added) = kept(&context, &facts);
    assert!(whole.chars().count() <= 20_000, "{}", whole.chars().count());
    assert_eq!(added.len(), 1);
    let full = "x".repeat(20_000);
    assert_eq!(kept(&full, &facts), (full.clone(), Vec::new()));
}
