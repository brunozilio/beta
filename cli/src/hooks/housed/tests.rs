use super::hook;
use crate::hooks::reminders::testing::{Bed, fired};
use json::Value;
use sdk::Attempt;
use sdk::hook::{Event, Hook, HookResult, Update};
use sdk::ports::Files;

const TREES: [&str; 2] = ["/work/api", "/work/web"];

fn bed() -> Bed {
    let bed = Bed::default();
    for path in [
        "api/src/a.rs",
        "api/x.md",
        "web/page/b.js",
        "web/x.md",
        "notes/n.md",
    ] {
        bed.disk.write(&format!("/work/{path}"), "x").unwrap();
    }
    bed
}

fn given(tool: &str, value: &str) -> Value {
    let key = match tool {
        "Grep" | "Glob" => "path",
        "Pattern" => "pattern",
        _ => "file_path",
    };
    json::parse(&format!(r#"{{"{key}":"{value}"}}"#)).unwrap()
}

fn asked(hooks: &[Box<dyn Hook>], bed: &Bed, tool: &str, args: &Value) -> HookResult {
    let attempt = Attempt {
        tool,
        args,
        read_only: true,
        edits: false,
        paths: &[],
        root: "/work",
        files: &bed.disk,
        skill: None,
    };
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    fired(hooks, &bed.ctx(), &event, true)
}

fn taken(trees: &[&str], tool: &str, path: &str) -> Option<String> {
    let trees: Vec<String> = trees.iter().map(|tree| tree.to_string()).collect();
    let hooks = [hook("/work", &trees).unwrap()];
    let args = given(tool, path);
    let tool = if tool == "Pattern" { "Glob" } else { tool };
    let Some(Update::Args(args)) = asked(&hooks, &bed(), tool, &args).update else {
        return None;
    };
    let keys = ["file_path", "path", "pattern"];
    let found = keys.iter().find_map(|key| args.get(key));
    found.and_then(Value::as_str).map(str::to_string)
}

#[test]
fn a_path_written_from_a_repository_is_taken_from_the_one_that_holds_it() {
    let two = |tool: &str, path: &str| taken(&TREES, tool, path);
    assert_eq!(two("Read", "src/a.rs").as_deref(), Some("api/src/a.rs"));
    assert_eq!(two("Grep", "page").as_deref(), Some("web/page"));
    assert_eq!(
        two("Read", "/work/src/a.rs").as_deref(),
        Some("api/src/a.rs")
    );
    assert_eq!(
        two("Write", "src/new.rs").as_deref(),
        Some("api/src/new.rs")
    );
    assert_eq!(
        two("Pattern", "page/**/*.js").as_deref(),
        Some("web/page/**/*.js")
    );
    for path in [
        "x.md",
        "new.md",
        "lib/new.rs",
        "api/src/a.rs",
        "notes/n.md",
        "/etc/passwd",
        "~/x",
        "../x",
        ".agents/plans/p.md",
        "/work/.agents/plans/p.md",
        "/work",
    ] {
        assert_eq!(two("Write", path), None, "{path}");
    }
}

#[test]
fn what_is_new_goes_to_the_only_repository_and_a_plan_stays_with_the_task() {
    let one = |path: &str| taken(&TREES[..1], "Write", path);
    assert_eq!(one("lib/new.rs").as_deref(), Some("api/lib/new.rs"));
    assert_eq!(one("new.md").as_deref(), Some("api/new.md"));
    assert_eq!(one(".agents/plans/p.md"), None);
    assert_eq!(one("notes/other.md"), None);
    assert!(hook("/work", &[]).is_none());
}

#[test]
fn the_result_names_the_real_path_once() {
    let hooks = [hook("/work", &["/work/api".to_string()]).unwrap()];
    let bed = bed();
    let first = asked(&hooks, &bed, "Read", &given("Read", "src/a.rs"));
    let Some(Update::Args(args)) = first.update else {
        panic!("not taken");
    };
    let told = asked(&hooks, &bed, "Read", &args).context.unwrap();
    assert!(told.contains("api/src/a.rs"), "{told}");
    assert!(asked(&hooks, &bed, "Read", &args).context.is_none());
}
