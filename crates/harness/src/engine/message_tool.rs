use super::Engine;
use crate::mail::Letter;
use json::Value;
use json::schema::{Schema, required};
use runtime::held;
use sdk::tool::text;
use sdk::{Tool, ToolCtx};

pub struct MessageTool<'a> {
    pub engine: &'a Engine<'a>,
}

impl Tool for MessageTool<'_> {
    fn name(&self) -> &'static str {
        "send_message"
    }

    fn description(&self) -> &'static str {
        "Sends a message to an agent of this session, which carries on with what it already knows and answers, \
         or to the agent of another open session on this machine, which reads it with its next message or tool call. \
         list_agents shows who can be reached."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "to",
                Schema::String,
                "An agent id from an agent's report or list_agents, or a session id from list_agents",
            ),
            required(
                "message",
                Schema::String,
                "What to say, with everything the other agent needs",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let (to, message) = (text(args, "to")?, text(args, "message")?);
        let engine = self.engine;
        let thread = held(engine.threads).take(to);
        if let Some(thread) = thread {
            return engine.talk(ctx.front, thread, message, args);
        }
        let letter = Letter {
            from: engine.conversation.to_string(),
            text: message.to_string(),
        };
        let name = format!("{:013}-{}", ctx.clock.now_ms().max(0), ctx.random.token(6));
        engine.mail().send(&letter, to, &name)?;
        Ok(format!(
            "sent to session {to}; its agent reads it with its next message or tool call"
        ))
    }
}
