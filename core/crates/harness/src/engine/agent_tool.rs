use super::Engine;
use crate::dispatch::Started;
use json::Value;
use json::schema::{Schema, optional, required};
use runtime::held;
use sdk::tool::text;
use sdk::{Block, Message, Role, Tool, ToolCtx};

const ABOUT: &str = "Hands a task to another agent, which works on its own and reports back. \
     It starts with no memory of this conversation, so the prompt must carry everything it needs, \
     except an agent that inherits the conversation (fork), which only needs the directive.";

const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

pub struct AgentTool<'a> {
    pub engine: &'a Engine<'a>,
    pub started: &'a Started,
}

impl Tool for AgentTool<'_> {
    fn name(&self) -> &'static str {
        "Agent"
    }

    fn description(&self) -> &'static str {
        self.engine.parts.agent_about.unwrap_or(ABOUT)
    }

    fn schema(&self) -> Schema {
        let mut fields = vec![
            required(
                "description",
                Schema::String,
                "A short (3 to 5 word) description of the task, shown on screen while it works, in the person's language",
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
                "effort",
                Schema::Choice(&EFFORTS),
                "Reasoning effort for this agent; the provider keeps it to what the model takes",
            ),
        ];
        let models = self.engine.parts.models.as_ref();
        if let Some(offered) = models.and_then(|models| models.offered()) {
            fields.insert(
                4,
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
        let mut thread = engine.open(agent.name(), label);
        if agent.fork() {
            thread.messages = inherited(&held(&engine.seen), crate::notes::FORKED);
        }
        thread.place.started_by = self.started.to_vec();
        thread.place.model = args
            .get("model")
            .and_then(Value::as_str)
            .map(str::to_string);
        thread.place.effort = args
            .get("effort")
            .and_then(Value::as_str)
            .map(str::to_string);
        engine.talk(ctx.front, thread, prompt, args)
    }
}

pub(super) fn inherited(seen: &[Message], forked: &str) -> Vec<Message> {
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
