use super::{Engine, Quick, user};
use json::Value;
use json::schema::Schema;
use sdk::{Block, Message, Role, Tool, ToolCtx};

const RESULT_BYTES: usize = 2_000;

pub struct AdvisorTool<'a> {
    pub engine: &'a Engine<'a>,
}

impl Tool for AdvisorTool<'_> {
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

    fn run(&self, _ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
        if !self.engine.advisor {
            return Err(self.engine.parts.prompts.advisor_off.to_string());
        }
        let seen = runtime::held(&self.engine.seen);
        if seen.is_empty() {
            return Err("there is no transcript to review yet".to_string());
        }
        let lines: Vec<String> = seen.iter().map(rendered).collect();
        let transcript = format!("<transcript>\n{}\n</transcript>", lines.join("\n\n"));
        drop(seen);
        let advice = self.engine.once(Quick {
            tier: Some("plan"),
            system: self.engine.parts.prompts.advisor,
            messages: vec![user(vec![Block::Text(transcript)])],
            label: "advisor",
        });
        advice.map_err(|refusal| refusal.message)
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
