mod told;

use crate::agents::choices::PLAN;
use crate::prompts::{ADVISOR, ADVISOR_OFF};
use json::Value;
use json::schema::Schema;
use sdk::hook::{Hook, Llm};
use sdk::{Block, Message, Role, Tool, ToolCtx};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const ADVISOR_KEY: &str = "advisor";
const RESULT_BYTES: usize = 2_000;

#[derive(Default)]
struct Switch {
    on: AtomicBool,
    told: AtomicBool,
}

pub struct Advisor {
    switch: Arc<Switch>,
}

pub fn pair() -> (Box<dyn Tool>, Vec<Box<dyn Hook>>) {
    let switch = Arc::new(Switch::default());
    let tool = Advisor {
        switch: Arc::clone(&switch),
    };
    (Box::new(tool), told::hooks(&switch))
}

pub fn on(config: &Value) -> bool {
    chosen(config.get(ADVISOR_KEY))
}

pub fn chosen(section: Option<&Value>) -> bool {
    matches!(section, Some(Value::Bool(true)))
}

impl Tool for Advisor {
    fn name(&self) -> &'static str {
        "Advisor"
    }

    fn description(&self) -> &'static str {
        "Asks a stronger reviewer model for advice; it sees this whole conversation, so it takes no parameters. It answers only while the person has the advisor turned on."
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn main_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
        if !self.switch.on.load(Ordering::SeqCst) {
            return Err(ADVISOR_OFF.to_string());
        }
        let core = ctx
            .core
            .ok_or("the advisor runs only inside a session; ask in the conversation")?;
        let seen = core.messages();
        if seen.is_empty() {
            return Err("there is no transcript to review yet".to_string());
        }
        let lines: Vec<String> = seen.iter().map(rendered).collect();
        let transcript = format!("<transcript>\n{}\n</transcript>", lines.join("\n\n"));
        core.llm(Llm {
            label: "advisor",
            model: Some(PLAN),
            system: Some(ADVISOR),
            messages: vec![Message {
                role: Role::User,
                blocks: vec![Block::Text(transcript)],
            }],
            ..Llm::default()
        })
    }
}

fn rendered(message: &Message) -> String {
    let role = match message.role {
        Role::User => "user",
        Role::Assistant => "assistant",
    };
    let parts: Vec<String> = message.blocks.iter().filter_map(shown).collect();
    format!("{role}: {}", parts.join("\n"))
}

fn shown(block: &Block) -> Option<String> {
    match block {
        Block::Text(text) | Block::Reminder(text) => Some(text.clone()),
        Block::Image(_) => Some("[image]".to_string()),
        Block::ToolUse { name, input, .. } => Some(format!("[calls {name} {}]", input.to_json())),
        Block::ToolResult {
            content, is_error, ..
        } => {
            let label = if *is_error { "failed" } else { "result" };
            let text = sdk::estimate::head(content, RESULT_BYTES);
            Some(format!("[{label}] {text}"))
        }
        Block::Thinking { .. } | Block::Native { .. } => None,
    }
}

#[cfg(test)]
mod tests;
