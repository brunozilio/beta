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
        let path = args::path(ctx, input, "file_path")?;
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

    fn preview(&self, ctx: &ToolCtx, input: &Value) -> Option<String> {
        let shown = args::filled(input, "file_path").ok()?;
        let content = sdk::tool::text(input, "content").ok()?;
        let before = ctx
            .files
            .read(&args::resolve(ctx.root, shown))
            .unwrap_or_default();
        sys::diff::unified(shown, &before, content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::{Rig, args};

    #[test]
    fn writes_a_new_file_under_the_root() {
        let rig = Rig::new();
        let out = WriteFile
            .run(
                &rig.ctx(),
                &args(r#"{"file_path":"src/a.rs","content":"x\ny\n"}"#),
            )
            .unwrap();
        assert_eq!(rig.content("/work/src/a.rs"), "x\ny\n");
        assert!(out.contains("2 lines"));
    }

    #[test]
    fn a_new_file_previews_as_all_additions() {
        let rig = Rig::new();
        let diff = WriteFile
            .preview(
                &rig.ctx(),
                &args(r#"{"file_path":"a.txt","content":"x\ny\n"}"#),
            )
            .unwrap();
        assert_eq!(diff, "--- a.txt\n+++ a.txt\n@@ -0,0 +1,2 @@\n+x\n+y\n");
        assert_eq!(ui::diffview::target(&diff), Some(("a.txt", true)));
    }

    #[test]
    fn an_existing_file_previews_the_changed_lines() {
        let rig = Rig::new().with_file("/work/a.txt", "x\ny\n");
        let diff = WriteFile
            .preview(
                &rig.ctx(),
                &args(r#"{"file_path":"a.txt","content":"x\nz\n"}"#),
            )
            .unwrap();
        assert!(diff.contains("-y\n+z\n"));
        assert_eq!(ui::diffview::target(&diff), Some(("a.txt", false)));
    }

    #[test]
    fn identical_content_has_no_preview() {
        let rig = Rig::new().with_file("/work/a.txt", "x\n");
        let preview = WriteFile.preview(
            &rig.ctx(),
            &args(r#"{"file_path":"a.txt","content":"x\n"}"#),
        );
        assert_eq!(preview, None);
    }

    #[test]
    fn a_missing_content_says_what_to_pass() {
        let rig = Rig::new();
        let err = WriteFile
            .run(&rig.ctx(), &args(r#"{"file_path":"a.txt"}"#))
            .unwrap_err();
        assert!(err.contains("content is missing"));
    }

    #[test]
    fn is_not_read_only_and_exposes_its_path() {
        assert!(!WriteFile.read_only());
        assert_eq!(WriteFile.paths(&args(r#"{"file_path":"a"}"#)), vec!["a"]);
    }
}
