use super::Engine;
use crate::mail::Letter;
use json::Value;
use json::schema::{Schema, optional, required};
use runtime::held;
use sdk::tool::text;
use sdk::{Tool, ToolCtx};

pub struct MessageTool<'a> {
    pub engine: &'a Engine<'a>,
}

impl Tool for MessageTool<'_> {
    fn name(&self) -> &'static str {
        "SendMessage"
    }

    fn description(&self) -> &'static str {
        "Sends a message to an agent of this session, which carries on with what it already knows and answers, \
         to the agent of another session on this machine, which reads it with its next message or tool call (a closed one when it is resumed), \
         or to an agent outside this program that wrote with the `mail` command. ListAgents shows who can be reached."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "to",
                Schema::String,
                "An agent id from an agent's report or ListAgents, or a session id from ListAgents",
            ),
            optional(
                "message",
                Schema::String,
                "What to say, with everything the other agent needs; leave it out to only ask to hear when a session goes idle",
            ),
            optional(
                "summary",
                Schema::String,
                "A 5 to 10 word label for the message",
            ),
            optional(
                "notify_when_idle",
                Schema::Boolean,
                "For another session: send you one letter when it next waits for its person, or when it exits",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let to = text(args, "to")?;
        let message = args.get("message").and_then(Value::as_str).unwrap_or("");
        let notify = matches!(args.get("notify_when_idle"), Some(Value::Bool(true)));
        let engine = self.engine;
        if notify {
            engine.mail().watch_idle(to, engine.conversation)?;
            if message.is_empty() {
                return Ok(format!(
                    "you will get one letter when session {to} next goes idle or exits"
                ));
            }
        }
        if message.is_empty() {
            return Err("message is empty; say something, or pass notify_when_idle to only hear when a session goes idle".to_string());
        }
        let thread = held(engine.threads).take(to);
        if let Some(thread) = thread {
            return engine.talk(ctx.front, thread, message, args);
        }
        let letter = Letter {
            from: engine.conversation.to_string(),
            text: message.to_string(),
            outside: false,
        };
        let name = format!("{:013}-{}", ctx.clock.now_ms().max(0), ctx.random.token(6));
        match engine.mail().send(&letter, to, &name)? {
            true => Ok(format!(
                "sent to {to}; its agent reads it with its next message or tool call"
            )),
            false => Ok(format!(
                "sent to session {to}, which is closed; its agent reads it when the session is resumed"
            )),
        }
    }
}
