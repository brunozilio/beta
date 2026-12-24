use super::{Project, Projects, checked};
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

#[test]
fn a_squad_keeps_what_goes_on_without_a_person_and_everything_does_until_it_chooses() {
    let folder = Scratch::new("autonomy");
    let path = folder.text();
    let asked = |level: &str, before: Option<&Project>| {
        let body = format!(r#"{{"name":"Shop","folders":["{path}"]{level}}}"#);
        checked(&programs(), &parsed(&body), ("p", before))
    };
    let made = asked("", None).unwrap();
    assert_eq!(made.text("autonomy"), "merge");
    let off = asked(r#","autonomy":"off""#, Some(&made)).unwrap();
    assert_eq!(off.text("autonomy"), "off");
    assert_eq!(asked("", Some(&off)).unwrap().text("autonomy"), "off");
    let null = asked(r#","autonomy":null"#, Some(&off)).unwrap();
    assert_eq!(null.text("autonomy"), "off");
    for bad in [r#""always""#, r#""""#, r#"" ""#, "false", "[]"] {
        let given = format!(r#","autonomy":{bad}"#);
        for before in [None, Some(&off)] {
            let why = asked(&given, before).unwrap_err();
            assert!(why.contains("merge, fix or off"), "{bad} {why}");
        }
    }
}

#[test]
fn a_squad_s_monthly_limit_is_whole_dollars_and_nothing_or_zero_is_no_limit() {
    let folder = Scratch::new("limit");
    let path = folder.text();
    let asked = |limit: &str| {
        let body = format!(r#"{{"name":"Shop","folders":["{path}"]{limit}}}"#);
        checked(&programs(), &parsed(&body), ("p", None))
    };
    let kept = |limit: &str| asked(limit).unwrap().0.get("limit").cloned().unwrap();
    assert_eq!(kept(r#","limit":"500""#), json::Value::Number(500.0));
    assert_eq!(kept(r#","limit":500"#), json::Value::Number(500.0));
    for none in ["", r#","limit":"""#, r#","limit":0"#, r#","limit":null"#] {
        assert_eq!(kept(none), json::Value::Null, "{none}");
    }
    for bad in [
        r#","limit":-1"#,
        r#","limit":1.5"#,
        r#","limit":"a lot""#,
        r#","limit":1000001"#,
    ] {
        assert!(asked(bad).unwrap_err().contains("whole dollars"), "{bad}");
    }
    let before = asked(r#","limit":500"#).unwrap();
    let left = |body: &str| {
        let made = checked(&programs(), &parsed(body), ("p", Some(&before)));
        made.unwrap().0.get("limit").cloned().unwrap()
    };
    assert_eq!(left(r#"{"name":"Shop"}"#), json::Value::Number(500.0));
    assert_eq!(left(r#"{"limit":""}"#), json::Value::Null);
}
