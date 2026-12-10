use super::{args, walk::walk};
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

const MAX_LISTED: usize = 500;
const MAX_DEPTH: usize = 20;

pub struct ListFiles;

impl Tool for ListFiles {
    fn name(&self) -> &'static str {
        "list_files"
    }

    fn description(&self) -> &'static str {
        "List the files and folders in a folder. Skips .git, target, node_modules and what the .gitignore files ignore."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "folder",
                Schema::String,
                "Folder to list, relative to the project root",
            ),
            optional(
                "depth",
                Schema::Integer,
                "How many folder levels to show (default 1, maximum 20)",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let folder = args::path(ctx, input, "folder")?;
        let depth = args::count(input, "depth")?
            .unwrap_or(1)
            .clamp(1, MAX_DEPTH);
        let entries = walk(ctx.files, ctx.root, &folder, depth)?;
        if entries.is_empty() {
            return Ok("(empty folder)".into());
        }
        let mut lines: Vec<String> = entries
            .iter()
            .take(MAX_LISTED)
            .map(|entry| {
                let mark = if entry.folder { "/" } else { "" };
                format!("{}{mark}", entry.path)
            })
            .collect();
        if entries.len() > MAX_LISTED {
            lines.push(format!(
                "... {} more entries; list a deeper folder",
                entries.len() - MAX_LISTED
            ));
        }
        Ok(lines.join("\n"))
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "folder")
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
            .with_file("/work/.git/config", "")
            .with_file("/work/target/out", "")
            .with_file("/work/node_modules/m.js", "")
    }

    #[test]
    fn lists_one_level_and_marks_folders_skipping_noise() {
        let out = ListFiles
            .run(&rig().ctx(), &args(r#"{"folder":"."}"#))
            .unwrap();
        assert_eq!(out, "/work/a.rs\n/work/src/");
    }

    #[test]
    fn depth_goes_into_subfolders() {
        let out = ListFiles
            .run(&rig().ctx(), &args(r#"{"folder":".","depth":3}"#))
            .unwrap();
        assert_eq!(
            out,
            "/work/a.rs\n/work/src/\n/work/src/b.rs\n/work/src/deep/\n/work/src/deep/c.rs"
        );
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        let err = ListFiles
            .run(&rig().ctx(), &args(r#"{"folder":"nope"}"#))
            .unwrap_err();
        assert!(err.contains("nope"));
    }

    #[test]
    fn a_missing_folder_argument_says_what_to_pass() {
        let err = ListFiles.run(&rig().ctx(), &args("{}")).unwrap_err();
        assert!(err.contains("folder is missing"));
    }

    #[test]
    fn is_read_only() {
        assert!(ListFiles.read_only());
        assert_eq!(ListFiles.paths(&args(r#"{"folder":"src"}"#)), vec!["src"]);
    }
}
