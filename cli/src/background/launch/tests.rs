use super::super::{DETACHED, Launcher};
use super::{CHORE, chore, hooks};
use crate::hooks::reminders::testing::{Bed, Still, fired, fired_in};
use json::Value;
use sdk::hook::{Event, Update};
use sdk::ports::{Files, Shell};
use sdk::{Block, Message, Role};
use std::sync::Arc;

struct Starts;

impl Launcher for Starts {
    fn agent(&self, shell: &dyn Shell, task: &str) -> Result<String, String> {
        shell.start(&format!("agent-run {task}"), "/")
    }
}

struct Fails;

impl Launcher for Fails {
    fn agent(&self, _shell: &dyn Shell, _task: &str) -> Result<String, String> {
        Err("the shell is gone".to_string())
    }
}

fn said(role: Role, text: &str) -> Message {
    Message {
        role,
        blocks: vec![Block::Text(text.to_string())],
    }
}

fn start<'a>(args: &'a Value, messages: &'a [Message]) -> Event<'a> {
    Event::SubagentStart {
        agent: "scout",
        thread: "scout-1",
        prompt: "look",
        fork: !messages.is_empty(),
        args,
        root: "/work",
        messages,
    }
}

fn task(bed: &Bed, name: &str) -> Value {
    let path = format!("/home/agents/tasks/{name}.json");
    json::parse(&Files::read(&bed.disk, &path).unwrap()).unwrap()
}

#[test]
fn a_background_agent_is_launched_with_its_task_and_the_call_reports_at_once() {
    let (bed, hooks) = (Bed::default(), hooks(Some(Arc::new(Starts)), "/home"));
    let args =
        json::parse(r#"{"description":"Look around","run_in_background":true,"model":"haiku"}"#)
            .unwrap();
    let history = [said(Role::User, "fix it"), said(Role::Assistant, "forked")];
    let still = Still::default();
    *still.metadata.lock().unwrap() = json::parse(r#"{"mode":"careful"}"#).unwrap();
    let answer = fired_in(&hooks, &bed.ctx(), &start(&args, &history), (true, &still));
    let report = format!("Started scout-1 in the background as bg_1. {DETACHED}");
    assert_eq!(answer.update, Some(Update::Report(report)));
    assert_eq!(bed.disk.commands(), ["agent-run scout-1-session-tttttttt"]);
    let kept = task(&bed, "scout-1-session-tttttttt");
    let field = |key: &str| kept.get(key).and_then(Value::as_str).map(str::to_string);
    assert_eq!(field("prompt").as_deref(), Some("look"));
    assert_eq!(field("label").as_deref(), Some("Look around"));
    assert_eq!(field("parent").as_deref(), Some("session"));
    assert_eq!(field("model").as_deref(), Some("haiku"));
    assert_eq!(kept.get("root"), Some(&Value::Null));
    let history = kept.get("history").and_then(Value::as_array).unwrap();
    assert_eq!(history.len(), 2);
    let mode = kept
        .get("metadata")
        .and_then(|metadata| metadata.get("mode"));
    assert_eq!(mode.and_then(Value::as_str), Some("careful"));
}

#[test]
fn an_agent_run_here_is_left_alone_and_one_without_a_launcher_is_refused() {
    let args = json::parse(r#"{"description":"Look"}"#).unwrap();
    let bed = Bed::default();
    let launching = hooks(Some(Arc::new(Starts)), "/home");
    assert!(fired(&launching, &bed.ctx(), &start(&args, &[]), true).is_empty());
    let args = json::parse(r#"{"description":"Look","run_in_background":true}"#).unwrap();
    let alone = hooks(None, "/home");
    let refused = fired(&alone, &bed.ctx(), &start(&args, &[]), true).block;
    assert!(refused.is_some_and(|reason| reason.contains("without background")));
    let failing = hooks(Some(Arc::new(Fails)), "/home");
    let refused = fired(&failing, &bed.ctx(), &start(&args, &[]), true).block;
    assert_eq!(refused.as_deref(), Some("the shell is gone"));
    assert!(!bed.disk.exists("/home/agents/tasks/scout-1-session.json"));
}

#[test]
fn a_chore_runs_a_helper_apart_quietly_with_the_metadata_it_names() {
    let (bed, hooks) = (Bed::default(), hooks(Some(Arc::new(Starts)), "/home"));
    let metadata = json::parse(r#"{"mode":"accept_edits"}"#).unwrap();
    let input = chore("general_purpose", "Tidy", "tidy up", metadata);
    let event = Event::Custom {
        name: CHORE,
        input: &input,
    };
    let started = fired(&hooks, &bed.ctx(), &event, true).context;
    let expected = "general_purpose-chore in the background as bg_1";
    assert_eq!(started.as_deref(), Some(expected));
    let name = "general_purpose-chore-session-tttttttt";
    assert_eq!(bed.disk.commands(), [format!("agent-run {name}")]);
    let kept = task(&bed, name);
    assert_eq!(kept.get("quiet"), Some(&Value::Bool(true)));
    let mode = kept
        .get("metadata")
        .and_then(|metadata| metadata.get("mode"));
    assert_eq!(mode.and_then(Value::as_str), Some("accept_edits"));
    let alone = super::hooks(None, "/home");
    assert!(fired(&alone, &bed.ctx(), &event, true).block.is_some());
}
