use super::Engine;
use json::Value;
use json::schema::Schema;
use runtime::held;
use sdk::{Tool, ToolCtx};

const MINUTE_MS: i64 = 60_000;

pub struct AgentsTool<'a> {
    pub engine: &'a Engine<'a>,
}

impl Tool for AgentsTool<'_> {
    fn name(&self) -> &'static str {
        "list_agents"
    }

    fn description(&self) -> &'static str {
        "Lists who send_message can reach: the agents this session handed tasks to, and the other open sessions on this machine."
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
        let engine = self.engine;
        let me = engine.conversation;
        let now = ctx.clock.now_ms();
        let agents: Vec<String> = held(engine.threads)
            .listed()
            .into_iter()
            .map(|(id, agent, label)| format!("- {id} ({agent}): {label}"))
            .collect();
        let sessions: Vec<String> = engine
            .mail()
            .peers(me, now)
            .into_iter()
            .map(|peer| {
                let minutes = (now - peer.seen).max(0) / MINUTE_MS;
                match peer.outside {
                    true => format!(
                        "- {} (an agent outside this program), last active {minutes} min ago",
                        peer.id
                    ),
                    false => format!(
                        "- {} in {}, last active {minutes} min ago",
                        peer.id, peer.workspace
                    ),
                }
            })
            .collect();
        Ok(format!(
            "This session is {me}.\n\nAgents of this session:\n{}\n\nOther open sessions and outside agents on this machine:\n{}",
            listing(&agents),
            listing(&sessions)
        ))
    }
}

fn listing(lines: &[String]) -> String {
    match lines.is_empty() {
        true => "- none".to_string(),
        false => lines.join("\n"),
    }
}
