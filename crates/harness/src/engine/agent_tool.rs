use super::{Engine, Inner, Part, user};
use json::Value;
use json::schema::{Schema, required};
use sdk::tool::text;
use sdk::{Block, Show, Tool, ToolCtx};

pub struct AgentTool<'a> {
    pub engine: &'a Engine<'a>,
}

impl Tool for AgentTool<'_> {
    fn name(&self) -> &'static str {
        "agent"
    }

    fn description(&self) -> &'static str {
        "Hands a task to another agent, which works on its own and reports back. \
         It starts with no memory of this conversation, so the prompt must carry everything it needs."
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
        let helpers = self.engine.parts.helpers();
        let agent = helpers
            .iter()
            .find(|agent| agent.name() == name)
            .ok_or_else(|| {
                let known: Vec<&str> = helpers.iter().map(|agent| agent.name()).collect();
                format!(
                    "there is no agent named {name}; use one of: {}",
                    known.join(", ")
                )
            })?;
        ctx.front.show(&Show::AgentStart {
            agent: name,
            label,
            args,
        });
        let quiet = Inner::new(ctx.front, label);
        let mut messages = vec![user(vec![Block::Text(text(args, "prompt")?.to_string())])];
        let done = self
            .engine
            .work(agent.as_ref(), &quiet, &mut messages, Part::Helper);
        let done = done
            .map(|outcome| outcome.text)
            .map_err(|refusal| refusal.message);
        let (ok, said) = match &done {
            Ok(said) => (true, said.as_str()),
            Err(said) => (false, said.as_str()),
        };
        ctx.front.show(&Show::AgentDone { ok, text: said });
        done
    }
}
