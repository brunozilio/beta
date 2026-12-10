use super::Engine;
use json::Value;
use json::schema::{Schema, optional, required};
use runtime::held;
use sdk::tool::text;
use sdk::{Block, Message, Role, Tool, ToolCtx};

pub struct AgentTool<'a> {
    pub engine: &'a Engine<'a>,
}

impl Tool for AgentTool<'_> {
    fn name(&self) -> &'static str {
        "agent"
    }

    fn description(&self) -> &'static str {
        "Hands a task to another agent, which works on its own and reports back. \
         It starts with no memory of this conversation, so the prompt must carry everything it needs, \
         except an agent that inherits the conversation (fork), which only needs the directive. \
         The report ends with the agent's id; send_message to that id continues it with what it already knows. \
         With background, it runs in a separate process and the call returns at once; its report arrives later as a message."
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
            optional(
                "background",
                Schema::Boolean,
                "Run it apart and carry on: for long work you do not need to wait for",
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
        if matches!(args.get("background"), Some(Value::Bool(true))) {
            return engine.detach(agent, label, prompt);
        }
        let mut thread = held(engine.threads).open(agent.name(), label);
        if agent.inherits() {
            thread.messages = inherited(&held(&engine.seen), engine.parts.prompts.forked);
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
mod tests {
    use super::inherited;
    use sdk::{Block, Message, Role};

    fn said(role: Role, block: Block) -> Message {
        Message {
            role,
            blocks: vec![block],
        }
    }

    #[test]
    fn a_fork_inherits_the_conversation_without_the_call_that_started_it() {
        let call = Block::ToolUse {
            id: "c1".to_string(),
            name: "agent".to_string(),
            input: json::Value::Null,
        };
        let seen = vec![
            said(Role::User, Block::Text("fix the proxy".to_string())),
            said(Role::Assistant, call),
        ];
        let forked = inherited(&seen, "forked");
        assert_eq!(forked.len(), 2);
        assert_eq!(forked[0], seen[0]);
        assert_eq!(forked[1].role, Role::Assistant);
        assert!(inherited(&[], "forked").is_empty());
    }
}
