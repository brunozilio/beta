use super::Trail;
use super::acts::act as act_of;
use super::settled::Settled;
use builtin::tools::review::{BYPASS, PLAN};
use json::Value;
use remote::audit::{self, By};
use sdk::front::Request;
use sdk::hook::Event;
use sdk::{Answer, Question};
use std::path::PathBuf;
use std::sync::Arc;

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let path = std::env::temp_dir().join(format!("trail-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Home(path)
    }

    fn text(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }

    fn did(&self) -> Vec<String> {
        let kept = std::fs::read_to_string(audit::path(&self.0)).unwrap_or_default();
        let shown = |line: &str| {
            let line = json::parse(line).unwrap();
            let record = telemetry::logs::records(&line)[0].clone();
            let body = telemetry::logs::plain(record.get("body").unwrap());
            let attributes = record.get("attributes").and_then(Value::as_array).unwrap();
            let attributes = telemetry::logs::pairs(attributes);
            let entity = body.get("entity");
            let kind = entity.and_then(|entity| entity.get("type")?.as_str());
            let field = |name: &str| {
                let found = match name {
                    "name" => attributes.get("user.name"),
                    "did" => body.get("message"),
                    _ if kind == Some(name) => entity.and_then(|entity| entity.get("name")),
                    _ => body.get("unmapped").and_then(|unmapped| unmapped.get(name)),
                };
                found.and_then(Value::as_str).map(str::to_string)
            };
            let what = [
                "title",
                "agent",
                "folder",
                "cause",
                "tool",
                "command",
                "connector",
                "provider",
                "setting",
                "value",
                "mode",
            ];
            let about = what.iter().find_map(|name| field(name)).unwrap_or_default();
            let (name, did) = (field("name").unwrap(), field("did").unwrap());
            format!("{name} {did} {about}").trim_end().to_string()
        };
        kept.lines().map(shown).collect()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn ana() -> By {
    let mut by = By::owner("phone");
    by.who.id = "ana".to_string();
    by.who.name = "ana".to_string();
    by
}

fn act(trail: &Trail) {
    trail.line("s1", "the secret plan");
    trail.line("s1", "/provider claude KEY");
    let args = Value::Null;
    let request = Request {
        tool: "Bash",
        args: &args,
        preview: None,
        reason: None,
        from: None,
    };
    trail.acting(ana());
    trail.approved(&request, Answer::Yes);
    trail.approved(&request, Answer::No);
    let free = [Question {
        header: "Color",
        text: "Which?",
        choices: &[],
        multi: false,
    }];
    trail.answered(&free, Some(&vec![vec!["red".to_string()]]));
    trail.answered(&free, None);
}

#[test]
fn a_session_notes_who_did_what_and_never_the_words() {
    let home = Home::new("session");
    let trail = Trail::new(&home.text(), "/w", By::owner("terminal"));
    act(&trail);
    assert_eq!(
        home.did(),
        [
            "owner prompt",
            "owner command provider",
            "ana approve Bash",
            "ana deny Bash",
            "ana answer",
            "ana dismiss",
        ]
    );
    let kept = std::fs::read_to_string(audit::path(&home.0)).unwrap();
    for hidden in ["secret plan", "KEY", "red"] {
        assert!(!kept.contains(hidden), "{hidden}: {kept}");
    }
}

#[test]
fn a_plan_answered_is_told_from_a_question() {
    let home = Home::new("plan");
    let trail = Trail::new(&home.text(), "/w", By::owner("terminal"));
    let choices =
        [BYPASS, builtin::tools::review::MANUAL].map(|each| (each.to_string(), String::new()));
    let plan = [Question {
        header: PLAN,
        text: "# Plan",
        choices: &choices,
        multi: false,
    }];
    trail.answered(&plan, Some(&vec![vec![BYPASS.to_string()]]));
    trail.answered(&plan, Some(&vec![vec!["do less".to_string()]]));
    trail.answered(&plan, None);
    assert_eq!(
        home.did(),
        [
            "owner plan accept bypass",
            "owner plan change",
            "owner plan dismiss"
        ]
    );
}

#[test]
fn a_run_the_board_watches_leaves_to_it_what_the_board_already_notes() {
    let home = Home::new("watched");
    let trail = Trail::printed(&home.text(), "/w", Some(ana()));
    act(&trail);
    assert!(home.did().is_empty());
    trail.note("connect", &[("connector", "jira")]);
    assert_eq!(home.did(), ["ana connect jira"]);
}

#[test]
fn connections_and_settings_are_noted_by_name_when_they_change() {
    let home = Home::new("settled");
    let trail = Arc::new(Trail::new(&home.text(), "/w", ana()));
    let settled = Settled::new(&trail);
    let saved = |config: &str, changed: bool| settled.saved(&json::parse(config).unwrap(), changed);
    saved(r#"{"connectors":[{"name":"old","url":"a"}]}"#, false);
    assert!(home.did().is_empty());
    saved(
        r#"{"connectors":[{"name":"old","url":"b"},{"name":"jira","token":"T0K"}],"model":"x:y"}"#,
        true,
    );
    saved(r#"{"providers":{"claude":{}},"hooks":["rm T0K"]}"#, true);
    assert_eq!(
        home.did(),
        [
            "ana reconnect old",
            "ana connect jira",
            "ana setting model",
            "ana disconnect old",
            "ana disconnect jira",
            "ana connect claude",
            "ana setting hooks",
            "ana setting model",
        ]
    );
    let kept = std::fs::read_to_string(audit::path(&home.0)).unwrap();
    assert!(!kept.contains("T0K"));
}

#[test]
fn a_dialog_drawn_again_is_one_line_until_another_line_is_run() {
    let home = Home::new("dialog");
    let trail = Trail::new(&home.text(), "/w", By::owner("terminal"));
    for title in ["Connect", "Connect", "Token"] {
        trail.dialog(title);
    }
    trail.line("s1", "/tools");
    trail.dialog("Token");
    assert_eq!(
        home.did(),
        [
            "owner dialog Connect",
            "owner dialog Token",
            "owner command tools",
            "owner dialog Token",
        ]
    );
}

#[test]
fn what_the_agent_runs_is_an_act_and_its_arguments_are_not_told() {
    let past = sdk::Past {
        tool: "Bash".to_string(),
        args: "rm secret".to_string(),
        ok: false,
    };
    let event = Event::PostToolUse {
        past: &past,
        text: "secret",
    };
    assert_eq!(
        act_of(&event),
        Some(("tool failed", vec![("tool", "Bash")]))
    );
    let added = Event::FolderAdded { folder: "/x" };
    assert_eq!(act_of(&added), Some(("folder add", vec![("folder", "/x")])));
    assert_eq!(act_of(&Event::Idle), None);
}
