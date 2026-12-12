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

    fn preview(&self, ctx: &ToolCtx, input: &Value) -> Option<String> {
        let change = plan(ctx, input).ok()?;
        sys::diff::unified(&change.shown, &change.before, &change.after)
    }
}

fn plan(ctx: &ToolCtx, input: &Value) -> Result<Change, String> {
    let shown = args::filled(input, "file_path")?;
    let old = args::filled(input, "old_string")?;
    let new = sdk::tool::text(input, "new_string")?;
    if old == new {
        return Err(
            "old_string and new_string are identical; pass the text you want instead".into(),
        );
    }
    let path = args::resolve(ctx.root, shown);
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
mod tests {
    use super::*;
    use testkit::{Rig, args};

    fn rig() -> Rig {
        Rig::new().with_file("/work/a.txt", "one\ntwo\ntwo\n")
    }

    #[test]
    fn replaces_a_unique_match() {
        let rig = rig();
        EditFile
            .run(
                &rig.ctx(),
                &args(r#"{"file_path":"a.txt","old_string":"one","new_string":"1"}"#),
            )
            .unwrap();
        assert_eq!(rig.content("/work/a.txt"), "1\ntwo\ntwo\n");
    }

    #[test]
    fn an_absent_old_text_tells_the_model_to_read_again() {
        let rig = rig();
        let err = EditFile
            .run(
                &rig.ctx(),
                &args(r#"{"file_path":"a.txt","old_string":"zzz","new_string":"1"}"#),
            )
            .unwrap_err();
        assert!(err.contains("not found") && err.contains("read the file again"));
    }

    #[test]
    fn a_repeated_old_text_asks_for_context_or_replace_all() {
        let rig = rig();
        let err = EditFile
            .run(
                &rig.ctx(),
                &args(r#"{"file_path":"a.txt","old_string":"two","new_string":"2"}"#),
            )
            .unwrap_err();
        assert!(err.contains("2 times") && err.contains("replace_all"));
        assert_eq!(rig.content("/work/a.txt"), "one\ntwo\ntwo\n");
    }

    #[test]
    fn replace_all_changes_every_occurrence() {
        let rig = rig();
        let out = EditFile
            .run(
                &rig.ctx(),
                &args(r#"{"file_path":"a.txt","old_string":"two","new_string":"2","replace_all":true}"#),
            )
            .unwrap();
        assert_eq!(rig.content("/work/a.txt"), "one\n2\n2\n");
        assert!(out.contains("2 occurrence"));
    }

    #[test]
    fn identical_old_and_new_are_refused() {
        let rig = rig();
        let err = EditFile
            .run(
                &rig.ctx(),
                &args(r#"{"file_path":"a.txt","old_string":"one","new_string":"one"}"#),
            )
            .unwrap_err();
        assert!(err.contains("identical"));
    }

    #[test]
    fn preview_is_a_unified_diff_the_screen_can_read() {
        let rig = rig();
        let diff = EditFile
            .preview(
                &rig.ctx(),
                &args(r#"{"file_path":"a.txt","old_string":"one","new_string":"1"}"#),
            )
            .unwrap();
        assert!(diff.contains("-one\n+1\n"));
        assert_eq!(ui::diffview::target(&diff), Some(("a.txt", false)));
        assert_eq!(rig.content("/work/a.txt"), "one\ntwo\ntwo\n");
    }

    #[test]
    fn preview_is_absent_when_the_edit_would_fail() {
        let rig = rig();
        let preview = EditFile.preview(
            &rig.ctx(),
            &args(r#"{"file_path":"a.txt","old_string":"q","new_string":"1"}"#),
        );
        assert_eq!(preview, None);
    }

    #[test]
    fn is_not_read_only_and_exposes_its_path() {
        assert!(!EditFile.read_only());
        assert_eq!(EditFile.paths(&args(r#"{"file_path":"a"}"#)), vec!["a"]);
    }
}
