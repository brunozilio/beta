use super::super::{ListAgents, Mail, SendMessage};
use crate::hooks::reminders::testing::Bed;
use json::Value;
use sdk::hook::{Core, Event, HookResult, Llm, Thread};
use sdk::{Message, Tool, ToolCtx};
use std::sync::Mutex;

#[derive(Default)]
struct Threads {
    told: Mutex<Vec<String>>,
}

impl Core for Threads {
    fn messages(&self) -> Vec<Message> {
        Vec::new()
    }

    fn skills(&self) -> Vec<String> {
        Vec::new()
    }

    fn llm(&self, _request: Llm) -> Result<String, String> {
        Err("no model".to_string())
    }

    fn tool(&self, _name: &str, _args: &Value) -> Result<String, String> {
        Err("no tool".to_string())
    }

    fn fire(&self, _event: &Event) -> HookResult {
        HookResult::default()
    }

    fn session(&self) -> String {
        "100-me".to_string()
    }

    fn threads(&self) -> Vec<Thread> {
        vec![Thread {
            id: "scout-1".to_string(),
            agent: "scout".to_string(),
            label: "Look".to_string(),
        }]
    }

    fn tell(&self, thread: &str, message: &str) -> Result<String, String> {
        self.told
            .lock()
            .unwrap()
            .push(format!("{thread}: {message}"));
        Ok("blue".to_string())
    }
}

fn lent<'a>(ctx: ToolCtx<'a>, core: &'a Threads) -> ToolCtx<'a> {
    ToolCtx {
        core: Some(core),
        ..ctx
    }
}

fn send(ctx: &ToolCtx, args: &str) -> Result<String, String> {
    let tool = SendMessage {
        home: "/home".to_string(),
    };
    tool.run(ctx, &json::parse(args).unwrap())
}

#[test]
fn a_message_continues_an_agent_of_this_session_or_becomes_a_letter_for_another() {
    let (bed, core) = (Bed::default(), Threads::default());
    let ctx = lent(bed.ctx(), &core);
    let said = send(&ctx, r#"{"to":"scout-1","message":"and the window?"}"#);
    assert_eq!(said, Ok("blue".to_string()));
    assert_eq!(*core.told.lock().unwrap(), ["scout-1: and the window?"]);
    let mail = Mail {
        files: &bed.disk,
        home: "/home",
    };
    mail.present("200-you", "/work", 0, None).unwrap();
    let said = send(&ctx, r#"{"to":"200-you","message":"tests are green"}"#).unwrap();
    assert!(said.starts_with("sent to 200-you"), "{said}");
    let letters = mail.take("200-you");
    assert_eq!(
        (letters[0].from.as_str(), letters[0].text.as_str()),
        ("100-me", "tests are green")
    );
    let unknown = send(&ctx, r#"{"to":"scout-9","message":"hi"}"#).unwrap_err();
    assert!(unknown.contains("ListAgents"), "{unknown}");
    let watched = send(&ctx, r#"{"to":"200-you","notify_when_idle":true}"#).unwrap();
    assert!(watched.contains("next goes idle or exits"));
    assert!(send(&ctx, r#"{"to":"200-you"}"#).is_err());
    assert!(send(&bed.ctx(), r#"{"to":"200-you","message":"x"}"#).is_err());
}

#[test]
fn list_agents_names_this_session_its_agents_and_the_other_open_sessions() {
    let (bed, core) = (Bed::default(), Threads::default());
    let ctx = lent(bed.ctx(), &core);
    let mail = Mail {
        files: &bed.disk,
        home: "/home",
    };
    mail.present("200-you", "/work/b", 0, None).unwrap();
    mail.present("100-me", "/work", 0, None).unwrap();
    let tool = ListAgents {
        home: "/home".to_string(),
    };
    let listed = tool.run(&ctx, &json::parse("{}").unwrap()).unwrap();
    assert!(listed.contains("This session is 100-me"), "{listed}");
    assert!(listed.contains("- scout-1 (scout): Look"));
    assert!(listed.contains("- 200-you in /work/b") && !listed.contains("- 100-me in"));
    let paged = tool.run(&ctx, &json::parse(r#"{"cursor":"5"}"#).unwrap());
    assert!(paged.unwrap().contains("machine:\n- none"));
    let bad = tool.run(&ctx, &json::parse(r#"{"cursor":"x"}"#).unwrap());
    assert!(bad.unwrap_err().contains("is not one a page gave"));
}

#[test]
fn only_a_message_to_an_agent_of_this_session_counts_as_reading() {
    let tool = SendMessage {
        home: "/home".to_string(),
    };
    let judged = |args: &str| tool.read_only_for(&json::parse(args).unwrap());
    assert!(judged(r#"{"to":"scout-1","message":"and the window?"}"#));
    assert!(judged(r#"{"to":"general_purpose-12","message":"go on"}"#));
    assert!(!judged(r#"{"to":"200-you","message":"run rm -rf"}"#));
    assert!(!judged(r#"{"to":"1734000000000-a1b2c3","message":"x"}"#));
    assert!(!judged(r#"{"to":"ci","message":"x"}"#));
    assert!(!judged(r#"{"message":"x"}"#));
    assert!(!tool.edits());
}

#[test]
fn a_message_judged_for_an_agent_of_this_session_never_leaves_it_as_a_letter() {
    let (bed, core) = (Bed::default(), Threads::default());
    let ctx = lent(bed.ctx(), &core);
    let mail = Mail {
        files: &bed.disk,
        home: "/home",
    };
    mail.present("scout-2", "/work", 0, None).unwrap();
    let refused = send(&ctx, r#"{"to":"scout-2","message":"hi"}"#).unwrap_err();
    assert!(refused.contains("ListAgents"), "{refused}");
    assert!(mail.take("scout-2").is_empty());
}
