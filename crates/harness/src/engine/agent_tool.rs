use super::Engine;
use super::isolated;
use json::Value;
use json::schema::{Schema, optional, required};
use runtime::held;
use sdk::tool::text;
use sdk::{Block, Message, Role, Tool, ToolCtx};

const MODELS: [&str; 4] = ["sonnet", "opus", "haiku", "fable"];
const ISOLATIONS: [&str; 1] = ["worktree"];
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

fn tier(model: &str) -> String {
    match model {
        "haiku" => "small",
        "sonnet" => "execute",
        _ => "main",
    }
    .to_string()
}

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
        Schema::Object(vec![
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
                "model",
                Schema::Choice(&MODELS),
                "Optional model for this agent: haiku for the small model, sonnet for the execute model, opus or fable for the main one",
            ),
            optional(
                "effort",
                Schema::Choice(&EFFORTS),
                "Reasoning effort for this agent; the provider keeps it to what the model takes",
            ),
            optional(
                "isolation",
                Schema::Choice(&ISOLATIONS),
                "worktree gives the agent its own git worktree of the workspace; it is removed when the agent changes nothing",
            ),
        ])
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
            thread.messages = inherited(&held(&engine.seen), engine.parts.prompts.forked);
        }
        thread.place.model = args.get("model").and_then(Value::as_str).map(tier);
        thread.place.effort = args
            .get("effort")
            .and_then(Value::as_str)
            .map(str::to_string);
        let worktree = match args.get("isolation").and_then(Value::as_str) {
            Some(_) => Some(isolated::open(ctx, &thread.id)?),
            None => None,
        };
        thread.place.root = worktree.as_ref().map(|made| made.folder.clone());
        if matches!(args.get("run_in_background"), Some(Value::Bool(true))) {
            return engine.detach(thread, prompt);
        }
        let said = engine.talk(ctx.front, thread, prompt, args);
        match worktree {
            Some(made) => said.map(|said| format!("{said}\n\n{}", made.close(ctx))),
            None => said,
        }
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
