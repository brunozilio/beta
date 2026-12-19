use super::glob::Glob;
use super::{args, walk::walk};
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

const MAX_LISTED: usize = 100;
const MAX_DEPTH: usize = 20;

pub struct Find;

impl Tool for Find {
    fn name(&self) -> &'static str {
        "Glob"
    }

    fn description(&self) -> &'static str {
        "Find files by name with a glob pattern such as **/*.ts or src/components/**/*.tsx, matched against the path below the folder searched. Returns the matching paths, at most 100. Skips .git, target, node_modules and what the .gitignore files ignore. To look inside files, use Grep."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "pattern",
                Schema::String,
                "The glob pattern to match files against",
            ),
            optional(
                "path",
                Schema::String,
                "The folder to search in, absolute or relative to the project root (default: the project root)",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let given = args::filled(input, "pattern")?;
        let pattern = Glob::new(given)?;
        let nested = given.contains('/');
        let folder = args::resolve(
            ctx.root,
            input.get("path").and_then(Value::as_str).unwrap_or("."),
        );
        let inside = format!("{}/", folder.trim_end_matches('/'));
        let found: Vec<String> = walk(ctx.files, ctx.root, &folder, MAX_DEPTH)?
            .into_iter()
            .filter(|entry| !entry.folder)
            .filter(|entry| {
                let relative = entry.path.strip_prefix(&inside).unwrap_or(&entry.path);
                (nested || !relative.contains('/')) && pattern.matches(relative)
            })
            .map(|entry| entry.path)
            .collect();
        if found.is_empty() {
            return Ok("No files found".into());
        }
        let mut lines: Vec<String> = found.iter().take(MAX_LISTED).cloned().collect();
        if found.len() > MAX_LISTED {
            lines.push(format!(
                "... {} more files; narrow the pattern or the path",
                found.len() - MAX_LISTED
            ));
        }
        Ok(lines.join("\n"))
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "path")
    }
}

#[cfg(test)]
mod tests;
