use super::node::Node;
use super::script::{self, Ran, Stop};
use super::testing::{Lent, Talk};
use super::{Code, answer};
use sdk::Tool;
use std::sync::Mutex;
use testkit::{Rig, Screen, args};

#[test]
fn what_a_script_logs_and_returns_reaches_the_model_in_parts() {
    let ran = Ran {
        logs: vec!["one".into(), "two".into()],
        result: Some("42".into()),
        error: None,
    };
    let said = answer(&ran).unwrap().text;
    assert_eq!(
        said,
        "<repl-output>\n<log>\none\ntwo\n</log>\n<result>\n42\n</result>\n</repl-output>"
    );
    let nothing = answer(&Ran::default()).unwrap().text;
    assert_eq!(
        nothing,
        "<repl-output>\n<result>\nundefined\n</result>\n</repl-output>"
    );
}

#[test]
fn a_script_that_throws_is_an_error_that_keeps_its_logs() {
    let ran = Ran {
        logs: vec!["before".into()],
        result: None,
        error: Some("Error: no (line 3)".into()),
    };
    let said = answer(&ran).unwrap_err();
    assert_eq!(
        said,
        "<repl-output>\n<log>\nbefore\n</log>\n<error>\nError: no (line 3)\n</error>\n</repl-output>"
    );
}

#[test]
fn a_long_return_is_cut_with_a_hint_to_return_less() {
    let ran = Ran {
        result: Some("x\n".repeat(40_000)),
        ..Ran::default()
    };
    let said = answer(&ran).unwrap().text;
    assert!(said.chars().count() < 32_000);
    assert!(said.contains("return less: count, filter or slice inside the script"));
}

#[test]
fn the_calls_a_script_asks_for_are_answered_in_order_until_it_is_done() {
    let (talk, wrote) = Talk::saying(&[
        "{\"calls\":[{\"name\":\"Read\",\"input\":{\"path\":\"a\"}},{\"name\":\"Bash\",\"input\":{\"command\":\"false\"}}]}\n",
        "{\"done\":{\"logs\":[\"seen\"],\"result\":\"ok\",\"error\":null}}\n",
    ]);
    let mut node = Node::talking(Box::new(talk));
    let lent = Lent::default();
    let ran = script::run(&mut node, &Screen::default(), &lent, "return 1", 5_000);
    let ran = ran.unwrap_or_else(|_| panic!("the script should end"));
    assert_eq!(ran.logs, vec!["seen"]);
    assert_eq!(ran.result.as_deref(), Some("ok"));
    let asked = lent.asked.lock().unwrap().clone();
    assert_eq!(
        asked[0],
        ("Read".to_string(), "{\"path\":\"a\"}".to_string())
    );
    let wrote = wrote.lock().unwrap().clone();
    assert!(wrote[0].starts_with("{\"run\":\"return 1\",\"tools\":[]}"));
    assert_eq!(
        wrote[1],
        "{\"results\":[{\"ok\":true,\"text\":\"Read said\"},{\"ok\":false,\"text\":\"exit status 1:\\nno\"}]}\n"
    );
}

#[test]
fn a_silent_script_stops_at_its_limit_and_a_cancelled_one_at_once() {
    let (talk, _) = Talk::saying(&[]);
    let mut node = Node::talking(Box::new(talk));
    let late = script::run(&mut node, &Screen::default(), &Lent::default(), "", 300);
    assert!(matches!(late, Err(Stop::Late(300))));
    let screen = Screen::default();
    screen.cancel();
    let cancelled = script::run(&mut node, &screen, &Lent::default(), "", 300);
    assert!(matches!(cancelled, Err(Stop::Cancelled)));
}

#[test]
fn a_stopped_script_drops_its_runner_so_the_next_one_starts_fresh() {
    let (talk, _) = Talk::saying(&[]);
    let code = Code {
        runners: Mutex::new(vec![(
            "main".to_string(),
            std::sync::Arc::new(Mutex::new(Some(Node::talking(Box::new(talk))))),
        )]),
    };
    let rig = Rig::new();
    let input = args(r#"{"code":"while (true) {}","timeout":1}"#);
    let said = code
        .run_calling(&rig.ctx(), &input, &Lent::default())
        .unwrap_err();
    assert!(said.contains("ran past 1000 milliseconds of its own and was stopped"));
    assert!(code.runner("main").lock().unwrap().is_none());
    assert!(!std::sync::Arc::ptr_eq(
        &code.runner("main"),
        &code.runner("explore-1")
    ));
}

#[test]
fn the_tool_reads_runs_only_with_lent_calls_and_stays_with_the_main_agent() {
    let code = Code::default();
    assert!(code.read_only() && code.calls_tools() && !code.edits());
    assert!(code.absorbs("Read") && code.absorbs("Bash") && code.absorbs("LSP"));
    assert!(!code.absorbs("AskUserQuestion") && !code.absorbs("Agent") && !code.absorbs("REPL"));
    let said = code.run(&Rig::new().ctx(), &args(r#"{"code":"1"}"#));
    assert!(said.unwrap_err().contains("call the tools directly"));
    assert!(super::switched_on(None));
    assert!(super::switched_on(Some(&json::Value::Bool(true))));
    assert!(!super::switched_on(Some(&json::Value::Bool(false))));
}

#[test]
fn the_tool_is_offered_only_where_a_recent_node_answers() {
    let says = |status: i32, text: &str| {
        Ok(sdk::ports::Output {
            status,
            text: text.to_string(),
        })
    };
    let rig = Rig::new()
        .with_file("/opt/node/bin/node", "")
        .shell_says(says(0, "true\n"))
        .shell_says(says(0, "false\n"))
        .shell_says(says(127, "node: not found"))
        .shell_says(Err("no shell".to_string()));
    let path = "/usr/bin:/opt/node/bin";
    let check = |path: &str| super::runnable(&rig.files, &rig.shell, path, "/work");
    let checked: Vec<bool> = (0..4).map(|_| check(path)).collect();
    assert_eq!(checked, vec![true, false, false, false]);
    assert!(!check("/usr/bin"));
    assert_eq!(rig.shell.calls.lock().unwrap().len(), 4);
}
