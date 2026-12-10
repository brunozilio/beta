use super::Engine;
use json::Value;
use json::schema::{Schema, required};
use sdk::tool::text;
use sdk::{Tool, ToolCtx};

pub struct AgentTool<'a> {
    pub engine: &'a Engine<'a>,
}

impl Tool for AgentTool<'_> {
    fn name(&self) -> &'static str {
        "agent"
    }

    fn description(&self) -> &'static str {
        "Hands a task to another agent, which works on its own and reports back. \
         It starts with no memory of this conversation, so the prompt must carry everything it needs. \
         The report ends with the agent's id; send_message to that id continues it with what it already knows."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "agent",
                Schema::String,
                "The name of the agent, from the list in the instructions",
            ),
            required(
                "label",
                Schema::String,
                "Three to five words shown on screen while it works",
            ),
            required(
                "prompt",
                Schema::String,
                "The whole task, with what is already known",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let (name, label) = (text(args, "agent")?, text(args, "label")?);
        let prompt = text(args, "prompt")?;
        let engine = self.engine;
        let agent = engine.helper(name)?;
        let thread = engine.threads.borrow_mut().open(agent.name(), label);
        engine.talk(ctx.front, thread, prompt, args)
    }
}
