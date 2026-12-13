use super::files::absolute;
use crate::tools::lsp::Servers;
use json::Value;
use sdk::{Past, Reminder, ToolCtx};

const EDITS: [&str; 2] = ["Edit", "Write"];

pub struct Diagnostics {
    pub servers: Servers,
}

impl Reminder for Diagnostics {
    fn name(&self) -> &'static str {
        "diagnostics"
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, _main: bool) -> Option<String> {
        if !past.ok || !EDITS.contains(&past.tool.as_str()) {
            return None;
        }
        let args = json::parse(&past.args).ok()?;
        let path = args.get("file_path").and_then(Value::as_str)?;
        self.servers.errors(ctx, &absolute(ctx.root, path))
    }
}

#[cfg(test)]
mod tests;
