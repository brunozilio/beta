use super::{Folded, fold};
use crate::remembering::Fact;
use crate::testing::parsed;
use crate::value::{list, text};
use json::Value;

fn folded(events: &[&str]) -> (Vec<Value>, Folded) {
    let (mut items, mut state) = (Vec::new(), Folded::default());
    for event in events {
        fold(&mut items, &parsed(event), &mut state);
    }
    (items, state)
}

fn status(item: &Value) -> &str {
    text(item, "status")
}

#[test]
fn streamed_text_pieces_join_into_one_item() {
    let (items, _) = folded(&[
        r#"{"type":"text","text":"Hello "}"#,
        r#"{"type":"text","text":"there"}"#,
    ]);
    assert_eq!(items.len(), 1);
    assert_eq!(text(&items[0], "text"), "Hello there");
}

#[test]
fn a_result_closes_the_most_recent_open_call_of_the_same_tool() {
    let (items, _) = folded(&[
        r#"{"type":"tool_use","name":"REPL","input":{"code":"x"}}"#,
        r#"{"type":"tool_use","name":"Read","input":{"file_path":"a.txt"}}"#,
        r#"{"type":"tool_result","name":"Read","ok":true,"text":"hello"}"#,
        r#"{"type":"tool_result","name":"REPL","ok":false,"text":"boom"}"#,
    ]);
    assert_eq!(
        (status(&items[0]), text(&items[0], "output")),
        ("failed", "boom")
    );
    assert_eq!(
        (status(&items[1]), text(&items[1], "output")),
        ("done", "hello")
    );
}

fn outputs(items: &[Value]) -> Vec<&str> {
    items.iter().map(|item| text(item, "output")).collect()
}

#[test]
fn results_of_calls_of_one_tool_running_together_go_each_to_its_own_call() {
    let (items, _) = folded(&[
        r#"{"type":"tool_use","id":"c1","name":"Grep","input":{"pattern":"a"}}"#,
        r#"{"type":"tool_use","id":"c2","name":"Grep","input":{"pattern":"b"}}"#,
        r#"{"type":"tool_result","id":"c1","name":"Grep","ok":true,"text":"found a"}"#,
        r#"{"type":"tool_result","id":"c2","name":"Grep","ok":false,"text":"no b"}"#,
    ]);
    assert_eq!(outputs(&items), ["found a", "no b"]);
    assert_eq!((status(&items[0]), status(&items[1])), ("done", "failed"));
}

#[test]
fn a_call_id_used_again_by_a_later_script_closes_the_call_still_open() {
    let call = r#"{"type":"tool_use","id":"REPL-1","name":"Grep","input":{}}"#;
    let (items, _) = folded(&[
        call,
        r#"{"type":"tool_result","id":"REPL-1","name":"Grep","ok":true,"text":"before"}"#,
        call,
        r#"{"type":"tool_result","id":"REPL-1","name":"Grep","ok":true,"text":"after"}"#,
    ]);
    assert_eq!(outputs(&items), ["before", "after"]);
}

#[test]
fn a_result_with_an_id_closes_a_call_kept_without_one_and_never_another_call() {
    let (items, _) = folded(&[
        r#"{"type":"tool_use","name":"Grep","input":{}}"#,
        r#"{"type":"tool_use","id":"c2","name":"Grep","input":{}}"#,
        r#"{"type":"tool_result","id":"c1","name":"Grep","ok":true,"text":"first"}"#,
        r#"{"type":"tool_result","id":"c9","name":"Grep","ok":true,"text":"lost"}"#,
    ]);
    assert_eq!(outputs(&items), ["first", ""]);
    assert_eq!(status(&items[1]), "running");
}

#[test]
fn agents_working_together_each_get_their_own_report() {
    let (items, _) = folded(&[
        r#"{"type":"agent_start","id":"explore-1","agent":"explore","label":"A"}"#,
        r#"{"type":"agent_start","id":"explore-2","agent":"explore","label":"B"}"#,
        r#"{"type":"agent_done","id":"explore-1","ok":true,"text":"about a"}"#,
        r#"{"type":"agent_done","id":"explore-2","ok":true,"text":"about b"}"#,
    ]);
    assert_eq!(outputs(&items), ["about a", "about b"]);
}

#[test]
fn an_edit_a_script_makes_is_an_item_of_its_own_beside_the_script() {
    let (items, _) = folded(&[
        r#"{"type":"tool_use","name":"REPL","input":{"code":"await Edit(change)"}}"#,
        r#"{"type":"tool_use","name":"Edit","input":{"file_path":"a.ts","old_string":"two","new_string":"three"}}"#,
        r#"{"type":"tool_result","name":"Edit","ok":true,"text":"Replaced 1"}"#,
        r#"{"type":"tool_result","name":"REPL","ok":true,"text":"ok"}"#,
    ]);
    let names: Vec<&str> = items.iter().map(|item| text(item, "name")).collect();
    assert_eq!(names, ["REPL", "Edit"]);
    assert!(items.iter().all(|item| status(item) == "done"));
    let input = items[1].get("input").unwrap();
    assert_eq!(text(input, "new_string"), "three");
}

#[test]
fn the_plan_comes_from_its_file_unless_the_call_carries_one() {
    let written = r#"{"type":"tool_use","name":"Write","input":{"file_path":".agents/plans/free.md","content":"x"}}"#;
    let (_, state) = folded(&[
        written,
        r#"{"type":"tool_use","name":"ExitPlanMode","input":{}}"#,
    ]);
    assert_eq!(state.plan_path.as_deref(), Some(".agents/plans/free.md"));
    assert_eq!(state.plan, None);
    let given = r##"{"type":"tool_use","name":"ExitPlanMode","input":{"plan":"# Given"}}"##;
    assert_eq!(folded(&[given]).1.plan.as_deref(), Some("# Given"));
}

#[test]
fn the_result_ends_every_call_still_running_and_keeps_the_cost_and_the_session() {
    let (items, state) = folded(&[
        r#"{"type":"agent_start","id":"a","agent":"explore","label":"Look around"}"#,
        r#"{"type":"permission","id":1,"tool":"Bash","input":{}}"#,
        r#"{"type":"result","text":"Done","session":"s-1","duration_ms":1200,"usage":{"cost":0.5}}"#,
    ]);
    assert_eq!((status(&items[0]), status(&items[1])), ("done", "expired"));
    assert_eq!(items[2].get("cost"), Some(&Value::Number(0.5)));
    assert_eq!(items[2].get("duration"), Some(&Value::Number(1200.0)));
    assert_eq!(state.result.as_deref(), Some("Done"));
    assert_eq!(state.session.as_deref(), Some("s-1"));
}

#[test]
fn telemetry_notes_stay_out_of_the_timeline() {
    let (items, _) = folded(&[r#"{"type":"note","text":"Telemetry was not sent: refused"}"#]);
    assert!(items.is_empty());
}

#[test]
fn what_the_agent_asks_becomes_a_pending_ask_with_what_it_needs_to_be_shown() {
    let (items, state) = folded(&[
        r#"{"type":"permission","id":3,"tool":"Edit","input":{"file_path":"/w/a.ts"},"preview":null,"reason":null}"#,
    ]);
    assert_eq!(
        (text(&items[0], "ask"), status(&items[0])),
        ("permission", "pending")
    );
    assert_eq!(state.asked.as_ref(), Some(&items[0]));
    let question = r#"{"type":"question","id":1,"questions":[{"header":"Store","text":"Where?","choices":[],"multi":false}]}"#;
    assert_eq!(list(&folded(&[question]).0[0], "questions").len(), 1);
    let review = r##"{"type":"review","id":2,"pages":[{"name":"Plan","text":"# Do it"}]}"##;
    assert_eq!(folded(&[review]).1.plan.as_deref(), Some("# Do it"));
}

#[test]
fn a_command_s_output_becomes_console_lines_and_a_brief_is_withdrawn() {
    let (items, _) = folded(&[
        r#"{"type":"print","text":"jira  rest  ready"}"#,
        r#"{"type":"brief","text":"Checking..."}"#,
        r#"{"type":"withdraw"}"#,
        r#"{"type":"notice","text":"Connected"}"#,
        r#"{"type":"notice","text":"  "}"#,
    ]);
    let tones: Vec<&str> = items.iter().map(|item| text(item, "tone")).collect();
    assert_eq!(tones, ["print", "notice"]);
}

#[test]
fn a_dialog_stays_pending_until_it_is_closed_and_done_closes_whatever_is_left() {
    let (items, _) = folded(&[
        r#"{"type":"dialog","id":1,"kind":"pick","title":"Model","choices":["a","b"]}"#,
        r#"{"type":"dialog_closed","id":1}"#,
        r#"{"type":"dialog","id":2,"kind":"text","title":"Name"}"#,
        r#"{"type":"done","line":"/rename","ok":false,"error":"no title"}"#,
    ]);
    assert_eq!((status(&items[0]), status(&items[1])), ("closed", "closed"));
    assert_eq!(
        (text(&items[2], "kind"), text(&items[2], "text")),
        ("error", "no title")
    );
}

fn written(items: &[Value]) -> Vec<&str> {
    items.iter().map(|item| text(item, "text")).collect()
}

#[test]
fn a_line_for_the_memory_is_kept_apart_and_never_shown_however_it_is_cut() {
    let whole = "Done.\nrest of it\n- remember: tests use sh\nremains\nremember: port 80";
    for size in [1, 2, 7, whole.len()] {
        let (mut items, mut state) = (Vec::new(), Folded::default());
        let letters: Vec<char> = whole.chars().collect();
        for piece in letters.chunks(size) {
            let piece = json::Value::String(piece.iter().collect()).to_json();
            let event = format!(r#"{{"type":"text","text":{piece}}}"#);
            fold(&mut items, &parsed(&event), &mut state);
            let seen = written(&items).join("");
            assert!(
                !seen.contains("remember") && !seen.contains("port"),
                "{seen}"
            );
        }
        let words = json::Value::String(whole.to_string()).to_json();
        let event = format!(r#"{{"type":"result","text":{words}}}"#);
        fold(&mut items, &parsed(&event), &mut state);
        let seen = ["Done.\nrest of it\nremains\n", "Done.\nrest of it\nremains"];
        assert_eq!(written(&items), seen);
        assert_eq!(state.result.as_deref(), Some(seen[1]));
        assert_eq!(state.facts, ["tests use sh", "port 80"].map(Fact::new));
    }
}

#[test]
fn words_held_back_while_they_could_be_for_the_memory_are_shown_when_they_are_not() {
    let (items, state) = folded(&[
        r#"{"type":"text","text":"rem"}"#,
        r#"{"type":"tool_use","name":"Read","input":{}}"#,
        r#"{"type":"text","text":"ok\nre"}"#,
        r#"{"type":"done","ok":true}"#,
    ]);
    assert_eq!(written(&items), ["rem", "", "ok\nre"]);
    assert!(state.facts.is_empty());
}
