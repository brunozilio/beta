use super::files::absolute;
use super::hooked::{AFTER, Group, Reminded, context, done};
use crate::tools::lsp::bundle::{Bundle, Touched};
use json::Value;
use sdk::{Past, ToolCtx};

const FILE_TOOLS: [&str; 3] = ["Read", "Edit", "Write"];

pub struct Touches {
    pub touched: Touched,
    pub bundles: Vec<Bundle>,
}

impl Touches {
    pub fn reminded(self) -> Reminded {
        Group::new("touches", self)
            .on(AFTER, |me, ctx, event| {
                context(me.after(ctx.tools, done(event)?.0, ctx.main))
            })
            .done()
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, _main: bool) -> Option<String> {
        if !past.ok || !FILE_TOOLS.contains(&past.tool.as_str()) {
            return None;
        }
        let args = json::parse(&past.args).ok()?;
        let path = absolute(ctx.root, args.get("file_path").and_then(Value::as_str)?);
        let served = |bundle: &Bundle| Some((bundle.language, bundle.extension(&path)?));
        let (language, extension) = self.bundles.iter().find_map(served)?;
        self.touched.touch(language, extension);
        None
    }
}

#[cfg(test)]
mod tests;
