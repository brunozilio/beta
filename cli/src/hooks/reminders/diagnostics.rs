use super::files::absolute;
use super::hooked::{AFTER, Group, Reminded, context, done};
use crate::tools::lsp::Servers;
use json::Value;
use sdk::{Past, ToolCtx};

const EDITS: [&str; 2] = ["Edit", "Write"];

pub struct Diagnostics {
    pub servers: Servers,
}

impl Diagnostics {
    pub(super) fn reminded(self) -> Reminded {
        Group::new("diagnostics", self)
            .on(AFTER, |me, ctx, event| {
                context(me.after(ctx.tools, done(event)?.0, ctx.main))
            })
            .done()
    }

    pub fn after(&self, ctx: &ToolCtx, past: &Past, _main: bool) -> Option<String> {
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
