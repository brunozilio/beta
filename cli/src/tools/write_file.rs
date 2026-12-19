use super::args;
use json::Value;
use json::schema::{Schema, required};
use sdk::{Tool, ToolCtx};

pub struct WriteFile;

impl Tool for WriteFile {
    fn name(&self) -> &'static str {
        "Write"
    }

    fn description(&self) -> &'static str {
        "Create a file or replace it entirely with the given content. Prefer Edit for small changes."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "file_path",
                Schema::String,
                "File to write, relative to the project root, or an absolute path for a file outside it (~ is not expanded: write the home folder out)",
            ),
            required(
                "content",
                Schema::String,
                "Complete new content of the file",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let path = args::landing(ctx, args::filled(input, "file_path")?);
        let content = sdk::tool::text(input, "content")?;
        ctx.files.write(&path, content)?;
        Ok(format!(
            "Wrote {} lines ({} bytes) to {path}",
            content.lines().count(),
            content.len()
        ))
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "file_path")
    }

    fn declared(&self, ctx: &ToolCtx, input: &Value) -> Vec<String> {
        super::judged::declared(ctx, &self.paths(input))
    }

    fn preview(&self, ctx: &ToolCtx, input: &Value) -> Option<String> {
        let shown = args::filled(input, "file_path").ok()?;
        let content = sdk::tool::text(input, "content").ok()?;
        let before = ctx
            .files
            .read(&args::landing(ctx, shown))
            .unwrap_or_default();
        toolbox::diff::unified(shown, &before, content)
    }
}

#[cfg(test)]
mod tests;
