use super::args;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

pub struct EditFile;

struct Change {
    shown: String,
    path: String,
    before: String,
    after: String,
    replaced: usize,
}

impl Tool for EditFile {
    fn name(&self) -> &'static str {
        "Edit"
    }

    fn description(&self) -> &'static str {
        "Replace text in an existing file. old_string must match exactly once unless replace_all is true."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "file_path",
                Schema::String,
                "File to edit, relative to the project root, or an absolute path for a file outside it (~ is not expanded: write the home folder out)",
            ),
            required(
                "old_string",
                Schema::String,
                "Exact text to replace, including whitespace",
            ),
            required("new_string", Schema::String, "Text that takes its place"),
            optional(
                "replace_all",
                Schema::Boolean,
                "Replace every occurrence of old_string",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let change = plan(ctx, input)?;
        ctx.files.write(&change.path, &change.after)?;
        Ok(format!(
            "Replaced {} occurrence(s) in {}",
            change.replaced, change.shown
        ))
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "file_path")
    }

    fn declared(&self, ctx: &ToolCtx, input: &Value) -> Vec<String> {
        super::judged::declared(ctx, &self.paths(input))
    }

    fn preview(&self, ctx: &ToolCtx, input: &Value) -> Option<String> {
        let change = plan(ctx, input).ok()?;
        toolbox::diff::unified(&change.shown, &change.before, &change.after)
    }
}

fn plan(ctx: &ToolCtx, input: &Value) -> Result<Change, String> {
    let shown = args::filled(input, "file_path")?;
    let old = sdk::tool::text(input, "old_string")?;
    if old.is_empty() {
        return Err("old_string is empty; pass the exact text to replace".into());
    }
    let new = sdk::tool::text(input, "new_string")?;
    if old == new {
        return Err(
            "old_string and new_string are identical; pass the text you want instead".into(),
        );
    }
    let path = args::landing(ctx, shown);
    let before = ctx.files.read(&path)?;
    let found = before.matches(old).count();
    if found == 0 {
        return Err(format!(
            "old text not found in {shown}; read the file again and copy the text exactly, including whitespace"
        ));
    }
    if found > 1 && !args::flag(input, "replace_all") {
        return Err(format!(
            "old text appears {found} times in {shown}; add surrounding lines to make it unique or pass replace_all"
        ));
    }
    let after = before.replace(old, new);
    Ok(Change {
        shown: shown.into(),
        path,
        before,
        after,
        replaced: found,
    })
}

#[cfg(test)]
mod tests;
