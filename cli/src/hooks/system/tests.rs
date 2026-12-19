use super::{built, hooks};
use crate::hooks::reminders::testing::{Bed, fired};
use crate::prompts::{AGENTS_HEADING, SKILLS_HEADING};
use json::Value;
use sdk::hook::{Event, Room, Update};
use sdk::{Block, Message, Role};

fn chose(hooks: &[Box<dyn sdk::Hook>], bed: &Bed, style: &str) {
    let config = Value::Object(vec![(
        "style".to_string(),
        Value::String(style.to_string()),
    )]);
    let saved = Event::SettingsSaved {
        config: &config,
        changed: true,
    };
    fired(hooks, &bed.ctx(), &saved, true);
}

fn system(hooks: &[Box<dyn sdk::Hook>], bed: &Bed, main: bool) -> String {
    let built = Event::SystemPrompt {
        system: "You help.",
        agents: &[("scout", "Looks around")],
        skills: &[("tidy", "Tidies")],
    };
    match fired(hooks, &bed.ctx(), &built, main).update {
        Some(Update::System(system)) => system,
        other => panic!("expected a system prompt, found {other:?}"),
    }
}

#[test]
fn the_prompt_names_the_workspace_then_the_agents_and_skills_under_their_headings() {
    let (bed, hooks) = (Bed::default(), hooks());
    let told = format!(
        "You help.\n\nThe workspace is /work.\n\n{AGENTS_HEADING}\n- scout: Looks around\n\n{SKILLS_HEADING}\n- tidy: Tidies"
    );
    assert_eq!(system(&hooks, &bed, true), told);
    assert_eq!(
        built("You help.", "/w", "", (&[], &[])),
        "You help.\n\nThe workspace is /w."
    );
}

#[test]
fn a_chosen_style_follows_the_workspace_of_the_main_prompt_only_and_reminds_every_message() {
    let (bed, hooks) = (Bed::default(), hooks());
    chose(&hooks, &bed, "concise");
    let style = crate::styles::found("concise").unwrap();
    let main = system(&hooks, &bed, true);
    assert!(
        main.contains(&format!("/work.\n\n{}", style.instructions())),
        "{main}"
    );
    assert!(!system(&hooks, &bed, false).contains(style.instructions()));
    let message = Message {
        role: Role::User,
        blocks: vec![Block::Text("hi".to_string())],
    };
    let submitted = Event::UserPromptSubmit {
        text: "hi",
        message: &message,
        room: Room::default(),
    };
    let reminded = fired(&hooks, &bed.ctx(), &submitted, true).context;
    assert_eq!(reminded.as_deref(), Some(style.reminder()));
    chose(&hooks, &bed, "nothing");
    assert_eq!(fired(&hooks, &bed.ctx(), &submitted, true).context, None);
}
