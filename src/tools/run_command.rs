use super::args;
use json::Value;
use json::schema::{Schema, required};
use sdk::{Tool, ToolCtx};
use std::sync::{Arc, Mutex, PoisonError};

pub const COMMANDS: [&str; 10] = [
    "tools", "connect", "model", "advisor", "style", "config", "plugins", "lsp", "watch", "skills",
];

const UNATTENDED: &str = "no one is here to see a command through in this run; tell the person which command to type, such as /tools add <name> <url>";

#[derive(Clone, Default)]
pub struct Queue {
    asked: Arc<Mutex<Vec<String>>>,
}

impl Queue {
    pub fn take(&self) -> Vec<String> {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *asked)
    }

    fn push(&self, command: String) {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(command);
    }
}

pub fn allowed(command: &str) -> Result<String, String> {
    let command = command.trim();
    let name = command
        .strip_prefix('/')
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or("");
    match COMMANDS.contains(&name) {
        true => Ok(command.to_string()),
        false => Err(format!(
            "{command:?} is not a command the agent may run; start it with / and use one of: /{}",
            COMMANDS.join(", /")
        )),
    }
}

pub fn tool() -> (Box<dyn Tool>, Queue) {
    let queue = Queue::default();
    let tool = RunCommand {
        queue: queue.clone(),
    };
    (Box::new(tool), queue)
}

pub struct RunCommand {
    pub queue: Queue,
}

impl Tool for RunCommand {
    fn name(&self) -> &'static str {
        "RunSlashCommand"
    }

    fn description(&self) -> &'static str {
        "Change this program's own settings by running one of its slash commands, the way the person would type it, once they approve: /tools add <name> <url> [oauth | TOKEN_VARIABLE] connects an MCP server or a known service, /tools remove <name> removes one; /connect, /model, /advisor, /style, /config, /plugins, /lsp, /watch and /skills change the rest. A command runs when this turn ends, on the person's screen, so a sign-in opens their browser; its outcome comes back in the next message. Run /tools with no arguments to see the services and their names."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![required(
            "command",
            Schema::String,
            "The whole command with its arguments, such as /tools add sofik https://internal.sofik.ai/mcp oauth",
        )])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn edits(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let command = allowed(args::filled(input, "command")?)?;
        if !ctx.front.attended() {
            return Err(UNATTENDED.into());
        }
        self.queue.push(command.clone());
        Ok(format!(
            "{command} runs when this turn ends; end your turn now and its outcome comes back in the next message"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Queue, RunCommand};
    use sdk::Tool;
    use testkit::{Rig, args};

    fn tool(queue: &Queue) -> RunCommand {
        RunCommand {
            queue: queue.clone(),
        }
    }

    #[test]
    fn a_settings_command_is_kept_until_the_turn_ends_and_taken_once() {
        let queue = Queue::default();
        let input = args(r#"{"command":" /tools add sofik https://mcp.test/mcp oauth "}"#);
        let said = tool(&queue).run(&Rig::new().ctx(), &input).unwrap();
        assert!(said.contains("turn ends"));
        assert_eq!(
            queue.take(),
            ["/tools add sofik https://mcp.test/mcp oauth"]
        );
        assert!(queue.take().is_empty());
    }

    #[test]
    fn a_command_outside_the_settings_or_without_a_slash_is_refused_and_never_kept() {
        let queue = Queue::default();
        let rig = Rig::new();
        for command in [
            "/exit",
            "/clear",
            "tools add x https://x.test",
            "/",
            "/toolsx",
        ] {
            let input = args(&format!(r#"{{"command":"{command}"}}"#));
            let refused = tool(&queue).run(&rig.ctx(), &input).unwrap_err();
            assert!(refused.contains("/tools, /connect"), "{refused}");
        }
        assert!(queue.take().is_empty());
    }

    #[test]
    fn with_no_one_attending_the_command_is_refused_and_the_person_is_told_what_to_type() {
        let queue = Queue::default();
        let input = args(r#"{"command":"/tools add sofik https://mcp.test/mcp oauth"}"#);
        let refused = tool(&queue).run(&Rig::new().alone().ctx(), &input);
        assert!(refused.unwrap_err().contains("tell the person"));
        assert!(queue.take().is_empty());
    }

    #[test]
    fn it_always_asks_even_where_edits_are_accepted() {
        let tool = tool(&Queue::default());
        assert!(!tool.read_only() && !tool.edits());
    }
}
