mod aside;
mod command;
mod insights;
mod naming;
mod recap;
mod suggest;

pub use aside::aside;
pub use command::command_for;
pub use insights::{Insight, Insights};
pub use naming::{About, Asked, Classes, name, named, ranked, sorted};
pub use recap::recap;
pub use suggest::suggest;

use harness::Session;
use sdk::hook::Llm;
use sdk::{Block, Message, Role};

use builtin::agents::choices::SMALL;

fn spoken(messages: &[Message], seen: usize) -> String {
    let text = |message: &Message| {
        let words = message.blocks.iter().filter_map(|block| match block {
            Block::Text(text) => Some(text.as_str()),
            _ => None,
        });
        let who = if message.role == Role::User {
            "person"
        } else {
            "agent"
        };
        format!("{who}: {}", words.collect::<Vec<_>>().join("\n"))
    };
    let all: Vec<String> = messages.iter().map(text).collect();
    tail(&all.join("\n\n"), seen)
}

fn tail(text: &str, seen: usize) -> String {
    let skip = text.chars().count().saturating_sub(seen);
    text.chars().skip(skip).collect()
}

fn asked(
    session: &mut Session,
    (label, model): (&str, Option<&str>),
    system: &str,
    text: String,
) -> Result<String, String> {
    session.llm(Llm {
        label,
        model,
        system: Some(system),
        messages: vec![Message {
            role: Role::User,
            blocks: vec![Block::Text(text)],
        }],
        ..Llm::default()
    })
}
