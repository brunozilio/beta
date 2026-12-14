use super::Engine;
use json::Value;
use json::schema::{Schema, optional, required};
use runtime::held;
use sdk::tool::text;
use sdk::{Block, Message, Role, Tool, ToolCtx};

const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

pub struct AgentTool<'a> {
    pub engine: &'a Engine<'a>,
}

impl Tool for AgentTool<'_> {
    fn name(&self) -> &'static str {
        "Agent"
    }

    fn description(&self) -> &'static str {
        "Hands a task to another agent, which works on its own and reports back. \
         It starts with no memory of this conversation, so the prompt must carry everything it needs, \
         except an agent that inherits the conversation (fork), which only needs the directive. \
         The report ends with the agent's id; SendMessage to that id continues it with what it already knows. \
         With run_in_background, it runs in a separate process and the call returns at once; its report arrives later as a message."
    }

    fn schema(&self) -> Schema {
        let mut fields = vec![
            required(
                "description",
                Schema::String,
                "A short (3 to 5 word) description of the task, shown on screen while it works",
            ),
            required(
                "prompt",
                Schema::String,
                "The task for the agent to perform, with what is already known",
            ),
            required(
                "subagent_type",
                Schema::String,
                "The type of agent to use, from the list in the instructions",
            ),
            optional(
                "run_in_background",
                Schema::Boolean,
                "Run it apart and carry on: for long work you do not need to wait for",
            ),
            optional(
                "effort",
                Schema::Choice(&EFFORTS),
                "Reasoning effort for this agent; the provider keeps it to what the model takes",
            ),
        ];
        let models = self.engine.parts.models.as_ref();
        if let Some(offered) = models.and_then(|models| models.offered()) {
            fields.insert(
                5,
                optional("model", Schema::Choice(offered.names), offered.about),
            );
        }
        fields.extend(self.engine.parts.agent_options.iter().cloned());
        Schema::Object(fields)
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let (name, label) = (text(args, "subagent_type")?, text(args, "description")?);
        let prompt = text(args, "prompt")?;
        let engine = self.engine;
        let agent = engine.helper(name)?;
        let mut thread = held(engine.threads).open(agent.name(), label);
        if agent.inherits() {
            thread.messages = inherited(&held(&engine.seen), crate::notes::FORKED);
        }
        thread.place.model = args
            .get("model")
            .and_then(Value::as_str)
            .map(str::to_string);
        thread.place.effort = args
            .get("effort")
            .and_then(Value::as_str)
            .map(str::to_string);
        if matches!(args.get("run_in_background"), Some(Value::Bool(true))) {
            let prompt = engine.starting(ctx.front, &mut thread, agent, (prompt, args))?;
            return engine.detach(thread, &prompt);
        }
        engine.talk(ctx.front, thread, prompt, args)
    }
}

fn inherited(seen: &[Message], forked: &str) -> Vec<Message> {
    let mut messages = seen.to_vec();
    let calls = |message: &Message| {
        let mut blocks = message.blocks.iter();
        blocks.any(|block| matches!(block, Block::ToolUse { .. }))
    };
    if messages.last().is_some_and(calls) {
        messages.pop();
    }
    if messages
        .last()
        .is_some_and(|message| message.role == Role::User)
    {
        messages.push(Message {
            role: Role::Assistant,
            blocks: vec![Block::Text(forked.to_string())],
        });
    }
    messages
}

#[cfg(test)]
mod tests;
