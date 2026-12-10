use super::{Engine, Quick, user};
use crate::compact::rendered;
use json::Value;
use json::schema::Schema;
use sdk::{Block, Tool, ToolCtx};

pub struct AdvisorTool<'a> {
    pub engine: &'a Engine<'a>,
}

impl Tool for AdvisorTool<'_> {
    fn name(&self) -> &'static str {
        "advisor"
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
        let lines: Vec<String> = seen.iter().map(|message| rendered(message).1).collect();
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
