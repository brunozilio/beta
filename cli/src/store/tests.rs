use super::JsonFiles;
use crate::store::Store;
use crate::tools::testing::Answering;
use sdk::ToolCtx;
use sdk::hook::{By, Event, Hook, HookCtx, HookResult, SpanRef, TurnRef};
use sdk::ports::Files;
use std::sync::Mutex;
use testkit::{Memory, Rig, said};

pub(super) fn store(files: &Memory) -> JsonFiles<'_> {
    JsonFiles {
        files,
        home: "/home".to_string(),
    }
}

pub(super) struct Fired<'a> {
    rig: Rig,
    files: &'a Memory,
    core: Answering,
    metadata: Mutex<json::Value>,
    session: &'a str,
    root: &'a str,
    pub main: bool,
    pub by: By<'a>,
}

impl<'a> Fired<'a> {
    pub fn new(files: &'a Memory, session: &'a str, root: &'a str) -> Self {
        Fired {
            rig: Rig::new(),
            files,
            core: Answering::new(Vec::new(), ""),
            metadata: Mutex::new(json::Value::Null),
            session,
            root,
            main: true,
            by: By::Agent("main"),
        }
    }

    pub fn run(&self, hook: &dyn Hook, event: &Event) -> HookResult {
        let tools = ToolCtx {
            files: self.files,
            ..self.rig.ctx()
        };
        let ctx = HookCtx {
            session: self.session,
            metadata: &self.metadata,
            turn: TurnRef::default(),
            thread: "main",
            main: self.main,
            by: self.by,
            root: self.root,
            tools: &tools,
            core: &self.core,
            span: SpanRef::default(),
        };
        assert_eq!(hook.event(), event.name());
        hook.run(&ctx, event).unwrap()
    }
}

#[test]
fn a_conversation_saved_with_old_tool_names_comes_back_with_the_new_ones() {
    let files = Memory::default();
    let line = r#"{"role":"assistant","blocks":[{"type":"tool_use","id":"t1","name":"read_file","input":{"path":"a.rs"}}]}"#;
    files.write("/home/sessions/0002-b.jsonl", line).unwrap();
    let loaded = store(&files).load("0002-b").unwrap();
    let named = match &loaded[0].blocks[0] {
        sdk::Block::ToolUse { name, .. } => name.clone(),
        other => format!("{other:?}"),
    };
    assert_eq!(named, "Read");
}

#[test]
fn conversations_are_lines_of_json_under_sessions_and_come_back_in_order() {
    let files = Memory::default();
    let store = store(&files);
    store.append("0001-a", &[said("first")]).unwrap();
    store.append("0001-a", &[said("second")]).unwrap();
    assert_eq!(store.load("0001-a").unwrap().len(), 2);
    assert_eq!(
        files
            .read("/home/sessions/0001-a.jsonl")
            .unwrap()
            .lines()
            .count(),
        2
    );
    store.name("0001-a", "Kiro sign-in").unwrap();
    assert_eq!(store.title("0001-a").as_deref(), Some("Kiro sign-in"));
    assert_eq!(store.conversations(), vec!["0001-a".to_string()]);
    store.rewrite("0001-a", &[]).unwrap();
    assert!(store.conversations().is_empty());
}

#[test]
fn the_usage_of_each_call_is_a_line_of_json_beside_its_conversation() {
    let files = Memory::default();
    let store = store(&files);
    assert!(store.spending("0001-a").is_empty());
    let call = json::parse(r#"{"part":"main","input":12}"#).unwrap();
    store.spend("0001-a", &call).unwrap();
    store.spend("0001-a", &call).unwrap();
    files
        .append("/home/sessions/0001-a.usage", "{cut\n")
        .unwrap();
    assert_eq!(store.spending("0001-a"), vec![call.clone(), call.clone()]);
    assert!(store.conversations().is_empty());
    assert!(store.spend("../x", &call).is_err());
}

#[test]
fn the_configuration_is_config_json_and_a_broken_one_says_which_file_to_fix() {
    let files = Memory::default();
    let store = store(&files);
    assert_eq!(store.config(), Ok(None));
    store
        .save_config(&json::parse(r#"{"model":"a:b"}"#).unwrap())
        .unwrap();
    assert!(files.read("/home/config.json").unwrap().contains("a:b"));
    files.write("/home/config.json", "{oops").unwrap();
    assert!(store.config().unwrap_err().contains("/home/config.json"));
}

#[test]
fn an_id_that_could_leave_the_folder_is_refused() {
    let files = Memory::default();
    let store = store(&files);
    assert!(store.load("../config").is_err());
    assert!(store.append("a/b", &[]).is_err());
    assert!(store.name("", "t").is_err());
}

#[test]
fn a_conversation_cut_in_its_last_line_still_loads_and_is_mended_once() {
    let files = Memory::default();
    let store = store(&files);
    store.append("0001-a", &[said("first")]).unwrap();
    files
        .append("/home/sessions/0001-a.jsonl", "{\"role\":\"us")
        .unwrap();
    assert_eq!(store.load("0001-a").unwrap(), vec![said("first")]);
    store.mend("0001-a").unwrap();
    let text = files.read("/home/sessions/0001-a.jsonl").unwrap();
    assert_eq!(text.lines().count(), 1);
    assert!(text.ends_with('\n'));
    store.mend("0009-missing").unwrap();
}

#[test]
fn saving_the_configuration_leaves_no_lock_behind() {
    let files = Memory::default();
    let store = store(&files);
    store
        .save_config(&json::parse(r#"{"a":1}"#).unwrap())
        .unwrap();
    assert_eq!(files.read("/home/config.json").unwrap(), r#"{"a":1}"#);
    assert!(!files.exists("/home/config.json.lock"));
}
