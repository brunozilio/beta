use builtin::prompts::{ASIDE, ASIDE_TOOLS};
use harness::{Outcome, Session};
use sdk::hook::{Llm, Prefix};
use sdk::{Block, Front, Message, Refusal, Role, Show};

pub fn aside(session: &mut Session, front: &dyn Front, question: &str) -> Result<Outcome, Refusal> {
    let mut messages = session.messages().to_vec();
    messages.push(Message {
        role: Role::User,
        blocks: vec![
            Block::Text(question.to_string()),
            Block::Reminder(ASIDE.to_string()),
        ],
    });
    let from = session.calls();
    let asked = Llm {
        label: "aside",
        shown: true,
        prefix: Prefix::Main,
        messages,
        ..Llm::default()
    };
    let mut text = session.llm(asked).map_err(Refusal::from)?;
    let spent = session.spent_since(from);
    front.show(&Show::Usage {
        input: spent.peak,
        output: spent.output,
    });
    if text.is_empty() {
        text = ASIDE_TOOLS.to_string();
        front.show(&Show::Note(&text));
    }
    Ok(Outcome {
        text,
        input: spent.peak,
        output: spent.output,
        cancelled: front.cancelled(),
    })
}
