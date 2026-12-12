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
mod tests {
    use super::*;
    use testkit::{Rig, args};

    fn rig() -> Rig {
        Rig::new()
            .with_file("/work/a.rs", "")
            .with_file("/work/src/b.rs", "")
            .with_file("/work/src/deep/c.rs", "")
            .with_file("/work/src/deep/d.ts", "")
            .with_file("/work/.git/config", "")
            .with_file("/work/target/out.rs", "")
            .with_file("/work/node_modules/m.js", "")
    }

    fn found(input: &str) -> String {
        Find.run(&rig().ctx(), &args(input)).unwrap()
    }

    #[test]
    fn a_pattern_finds_files_at_any_depth_skipping_noise() {
        assert_eq!(
            found(r#"{"pattern":"**/*.rs"}"#),
            "/work/a.rs\n/work/src/b.rs\n/work/src/deep/c.rs"
        );
        assert_eq!(found(r#"{"pattern":"*.rs"}"#), "/work/a.rs");
        assert_eq!(
            found(r#"{"pattern":"*.ts","path":"src/deep"}"#),
            "/work/src/deep/d.ts"
        );
        assert_eq!(found(r#"{"pattern":"*.go"}"#), "No files found");
    }

    #[test]
    fn a_missing_folder_or_pattern_says_what_to_pass() {
        let missing = Find.run(&rig().ctx(), &args(r#"{"pattern":"*","path":"nope"}"#));
        assert!(missing.unwrap_err().contains("nope"));
        let empty = Find.run(&rig().ctx(), &args("{}")).unwrap_err();
        assert!(empty.contains("pattern is missing"));
        assert!(Find.read_only());
        assert_eq!(
            Find.paths(&args(r#"{"pattern":"*","path":"src"}"#)),
            vec!["src"]
        );
    }
}
