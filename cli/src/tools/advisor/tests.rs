use super::{ADVISOR_KEY, pair};
use crate::hooks::reminders::testing::{Bed, fired};
use crate::prompts::{ADVISOR, ADVISOR_GUIDANCE, ADVISOR_OFF};
use crate::tools::testing::Answering;
use json::Value;
use sdk::hook::{Event, Hook};
use sdk::{Block, Message, Role};

fn said(role: Role, text: &str) -> Message {
    Message {
        role,
        blocks: vec![Block::Text(text.to_string())],
    }
}

fn saved(hooks: &[Box<dyn Hook>], bed: &Bed, on: bool) {
    let config = Value::Object(vec![(ADVISOR_KEY.to_string(), Value::Bool(on))]);
    fired(
        hooks,
        &bed.ctx(),
        &Event::SettingsSaved {
            config: &config,
            changed: true,
        },
        true,
    );
}

fn told(hooks: &[Box<dyn Hook>], bed: &Bed) -> Option<String> {
    let message = said(Role::User, "go");
    let event = Event::UserPromptSubmit {
        text: "go",
        message: &message,
        room: sdk::hook::Room::default(),
    };
    fired(hooks, &bed.ctx(), &event, true).context
}

#[test]
fn the_advisor_answers_only_when_on_and_reviews_the_whole_transcript() {
    let (tool, hooks) = pair();
    let bed = Bed::default();
    let core = Answering::new(
        vec![
            said(Role::User, "plan the proxy"),
            said(Role::Assistant, "on it"),
        ],
        "Verify the refresh call.",
    );
    let ctx = core.lent(bed.ctx());
    let args = Value::Object(Vec::new());
    assert_eq!(tool.run(&ctx, &args), Err(ADVISOR_OFF.to_string()));
    saved(&hooks, &bed, true);
    assert_eq!(
        tool.run(&ctx, &args),
        Ok("Verify the refresh call.".to_string())
    );
    let asked = core.asked.lock().unwrap();
    let (label, model, system, messages) = &asked[0];
    assert_eq!(
        (label.as_str(), model.as_deref()),
        ("advisor", Some("plan"))
    );
    assert_eq!(system.as_deref(), Some(ADVISOR));
    let Block::Text(transcript) = &messages[0].blocks[0] else {
        panic!("the transcript is not text: {messages:?}")
    };
    assert_eq!(
        transcript,
        "<transcript>\nuser: plan the proxy\n\nassistant: on it\n</transcript>"
    );
    assert!(tool.main_only());
}

#[test]
fn the_main_agent_is_told_once_each_time_the_advisor_is_turned_on_or_off() {
    let (_, hooks) = pair();
    let bed = Bed::default();
    saved(&hooks, &bed, false);
    assert_eq!(told(&hooks, &bed), None);
    saved(&hooks, &bed, true);
    assert_eq!(told(&hooks, &bed).as_deref(), Some(ADVISOR_GUIDANCE));
    assert_eq!(told(&hooks, &bed), None);
    fired(
        &hooks,
        &bed.ctx(),
        &Event::SessionStart { resumed: true },
        true,
    );
    assert_eq!(told(&hooks, &bed).as_deref(), Some(ADVISOR_GUIDANCE));
    saved(&hooks, &bed, false);
    assert_eq!(told(&hooks, &bed).as_deref(), Some(ADVISOR_OFF));
}
