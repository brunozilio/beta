use super::node::Node;
use super::output;
use super::runner::{Detached, Runner};
use super::script::{self, Ended, Ran, Stop};
use super::testing::{Lent, Talk};
use super::{Code, Runners, watch};
use crate::hooks::reminders::testing::{fired, woke};
use sdk::Tool;
use sdk::hook::Event;
use testkit::{Rig, Screen, args};

fn runner(chunks: &[&str]) -> (Runner, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let (talk, wrote) = Talk::saying(chunks);
    let runner = Runner {
        node: Some(Node::talking(Box::new(talk))),
        ..Runner::default()
    };
    (runner, wrote)
}

#[test]
fn what_a_script_logs_and_returns_reaches_the_model_in_parts() {
    let ran = Ran {
        logs: vec!["one".into(), "two".into()],
        result: Some("42".into()),
        error: None,
    };
    assert_eq!(
        output::rendered(&ran),
        (
            "<repl-output>\n<log>\none\ntwo\n</log>\n<result>\n42\n</result>\n</repl-output>"
                .to_string(),
            false
        )
    );
    let failed = Ran {
        logs: Vec::new(),
        result: None,
        error: Some("Error: no (line 3)".into()),
    };
    assert_eq!(
        output::rendered(&failed),
        (
            "<repl-output>\n<error>\nError: no (line 3)\n</error>\n</repl-output>".to_string(),
            true
        )
    );
    assert!(
        output::rendered(&Ran::default())
            .0
            .contains("<result>\nundefined\n</result>")
    );
}

#[test]
fn a_long_return_is_cut_with_a_hint_to_return_less() {
    let ran = Ran {
        result: Some("x\n".repeat(40_000)),
        ..Ran::default()
    };
    let said = output::rendered(&ran).0;
    assert!(said.chars().count() < 32_000);
    assert!(said.contains("return less: count, filter or slice inside the script"));
}

#[test]
fn the_calls_a_script_asks_for_are_answered_in_order_until_it_is_done() {
    let (mut runner, wrote) = runner(&[
        "{\"calls\":[{\"name\":\"Read\",\"input\":{\"path\":\"a\"}},{\"name\":\"Bash\",\"input\":{\"command\":\"false\"}}]}\n",
        "{\"done\":{\"id\":0,\"logs\":[\"seen\"],\"result\":\"ok\",\"error\":null}}\n",
    ]);
    let lent = Lent::default();
    let ended = script::run(&mut runner, &Screen::default(), &lent, "return 1", 5_000);
    let Ok(Ended::Done(ran)) = ended else {
        panic!("the script should end");
    };
    assert_eq!(
        (ran.logs, ran.result.as_deref()),
        (vec!["seen".to_string()], Some("ok"))
    );
    let wrote = wrote.lock().unwrap().clone();
    assert!(wrote[0].starts_with("{\"run\":\"return 1\",\"id\":0,\"tools\":[]}"));
    assert_eq!(
        wrote[1],
        "{\"results\":[{\"ok\":true,\"text\":\"Read said\"},{\"ok\":false,\"text\":\"exit status 1:\\nno\"}]}\n"
    );
}

#[test]
fn the_last_images_a_script_got_come_with_its_result() {
    let calls = (1..=4).map(|at| format!("{{\"name\":\"Desktop\",\"input\":{at}}}"));
    let calls = calls.collect::<Vec<_>>().join(",");
    let asked = format!("{{\"calls\":[{calls}]}}\n");
    let done = "{\"done\":{\"id\":0,\"logs\":[],\"result\":\"ok\",\"error\":null}}\n";
    let runners = Runners::default();
    let (talk, _) = Talk::saying(&[&asked, done]);
    runners.of("main").lock().unwrap().node = Some(Node::talking(Box::new(talk)));
    let code = Code { runners };
    let rig = Rig::new();
    let input = args(r#"{"code":"1"}"#);
    let said = code
        .run_calling(&rig.ctx(), &input, &Lent::default())
        .unwrap();
    let seen: Vec<String> = said.images.into_iter().map(|each| each.data).collect();
    assert_eq!(seen, ["2", "3", "4"]);
}

#[test]
fn a_script_past_its_time_moves_to_the_background_and_a_cancel_stops_it() {
    let (mut runner, _) = runner(&[]);
    let moved = script::run(&mut runner, &Screen::default(), &Lent::default(), "", 300);
    assert!(matches!(moved, Ok(Ended::Moved(0))));
    let screen = Screen::default();
    screen.cancel();
    let cancelled = script::run(&mut runner, &screen, &Lent::default(), "", 300);
    assert!(matches!(cancelled, Err(Stop::Cancelled)));
    assert!(output::receipt(0, 300).contains("moved to the background"));
}

#[test]
fn a_background_script_that_ends_is_heard_and_its_waiting_calls_are_served() {
    let (mut runner, wrote) = runner(&[
        "{\"calls\":[{\"name\":\"Read\",\"input\":{}}]}\n",
        "{\"done\":{\"id\":4,\"logs\":[],\"result\":\"built\",\"error\":null}}\n",
    ]);
    runner.detached.push(Detached {
        id: 4,
        until_ms: i64::MAX,
    });
    runner.listen(0);
    assert!(runner.waiting() && runner.inbox.len() == 1);
    assert!(runner.finished[0].starts_with("Background script #4 finished:"));
    assert!(runner.finished[0].contains("built") && runner.detached.is_empty());
    script::drain(&mut runner, &Screen::default(), &Lent::default())
        .unwrap_or_else(|_| panic!("drain"));
    assert!(runner.inbox.is_empty());
    assert!(
        wrote.lock().unwrap()[0]
            .starts_with("{\"results\":[{\"ok\":true,\"text\":\"Read said\"}]}")
    );
}

#[test]
fn a_background_script_past_two_hours_is_stopped_and_said() {
    let (mut runner, _) = runner(&[]);
    runner.detached.push(Detached {
        id: 1,
        until_ms: 10,
    });
    runner.expire(11);
    assert!(runner.node.is_none() && runner.detached.is_empty());
    assert!(runner.finished[0].contains("reached its two-hour limit"));
}

#[test]
fn the_tool_returns_a_receipt_for_a_slow_script_and_the_reminder_brings_its_result() {
    let runners = Runners::default();
    let (talk, _) = Talk::saying(&[]);
    runners.of("main").lock().unwrap().node = Some(Node::talking(Box::new(talk)));
    let code = Code {
        runners: runners.clone(),
    };
    let rig = Rig::new();
    let input = args(r#"{"code":"await sleep(60000)","timeout":1000}"#);
    let said = code
        .run_calling(&rig.ctx(), &input, &Lent::default())
        .unwrap()
        .text;
    assert!(
        said.contains("Script #0 ran past 1000 milliseconds"),
        "{said}"
    );
    runners
        .of("main")
        .lock()
        .unwrap()
        .finished
        .push("Background script #0 finished:\nok".into());
    let hooks = watch::Background { runners }.reminded().hooks;
    assert_eq!(
        woke(&fired(&hooks, &rig.ctx(), &Event::Idle, true)),
        vec!["Background script #0 finished:\nok".to_string()]
    );
    assert!(fired(&hooks, &rig.ctx(), &Event::Idle, true).is_empty());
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
    assert!(!super::switched_on(Some(&json::Value::Bool(false))));
    assert!(!std::sync::Arc::ptr_eq(
        &code.runners.of("main"),
        &code.runners.of("explore-1")
    ));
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
}

#[test]
fn web_search_stays_in_the_model_list_so_a_provider_can_swap_in_its_native_search() {
    assert!(!Code::default().absorbs("WebSearch"));
}
