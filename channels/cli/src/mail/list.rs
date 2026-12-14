use super::Mail;
use super::send::NO_CORE;
use json::Value;
use json::schema::{Schema, optional};
use sdk::{Tool, ToolCtx};

const MINUTE_MS: i64 = 60_000;
const PAGE: usize = 50;

pub struct ListAgents {
    pub home: String,
}

impl Tool for ListAgents {
    fn name(&self) -> &'static str {
        "ListAgents"
    }

    fn description(&self) -> &'static str {
        "Lists who SendMessage can reach: the agents this session handed tasks to, and the other open sessions on this machine."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![optional(
            "cursor",
            Schema::String,
            "The cursor the last page gave, for the next one; leave it out for the first",
        )])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn main_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        let cursor = match args.get("cursor").and_then(Value::as_str) {
            None | Some("") => 0,
            Some(given) => given.parse::<usize>().map_err(|_| {
                format!("cursor {given:?} is not one a page gave; leave it out to start again")
            })?,
        };
        let core = ctx.core.ok_or(NO_CORE)?;
        let me = core.session();
        let now = ctx.clock.now_ms();
        let agents: Vec<String> = core
            .threads()
            .into_iter()
            .map(|thread| format!("- {} ({}): {}", thread.id, thread.agent, thread.label))
            .collect();
        let mail = Mail {
            files: ctx.files,
            home: &self.home,
        };
        let sessions: Vec<String> = mail
            .peers(&me, now)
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
        let total = sessions.len();
        let page: Vec<String> = sessions.into_iter().skip(cursor).take(PAGE).collect();
        let next = cursor + page.len();
        let more = match next < total {
            true => format!(
                "\n\n{} more; pass cursor \"{next}\" for the next page",
                total - next
            ),
            false => String::new(),
        };
        Ok(format!(
            "This session is {me}.\n\nAgents of this session:\n{}\n\nOther open sessions and outside agents on this machine:\n{}{more}",
            listing(&agents),
            listing(&page)
        ))
    }
}

fn listing(lines: &[String]) -> String {
    match lines.is_empty() {
        true => "- none".to_string(),
        false => lines.join("\n"),
    }
}
