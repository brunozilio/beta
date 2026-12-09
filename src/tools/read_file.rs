use super::args;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

const DEFAULT_LIMIT: usize = 2000;

pub struct ReadFile;

impl Tool for ReadFile {
    fn name(&self) -> &'static str {
        "read_file"
    }

    fn description(&self) -> &'static str {
        "Read a text file and return it with line numbers. Use offset and limit (in lines) for big files."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "path",
                Schema::String,
                "File to read, relative to the project root",
            ),
            optional(
                "offset",
                Schema::Integer,
                "First line to read, starting at 1",
            ),
            optional(
                "limit",
                Schema::Integer,
                "How many lines to read (default 2000)",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let path = args::path(ctx, input, "path")?;
        let offset = args::count(input, "offset")?.unwrap_or(1).max(1);
        let limit = args::count(input, "limit")?.unwrap_or(DEFAULT_LIMIT);
        if limit == 0 {
            return Err("limit is 0; pass 1 or more lines".into());
        }
        let text = ctx.files.read(&path)?;
        numbered(&text, offset, limit)
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "path")
    }
}

fn numbered(text: &str, offset: usize, limit: usize) -> Result<String, String> {
    let total = text.lines().count();
    if total == 0 {
        return Ok("(empty file)".into());
    }
    if offset > total {
        return Err(format!(
            "offset {offset} is past the end; the file has {total} lines"
        ));
    }
    let shown: Vec<String> = text
        .lines()
        .enumerate()
        .skip(offset - 1)
        .take(limit)
        .map(|(index, line)| format!("{:>6}\t{line}", index + 1))
        .collect();
    let last = offset - 1 + shown.len();
    let mut out = shown.join("\n");
    if last < total {
        out.push_str(&format!(
            "\n... {} more lines; call again with offset {}",
            total - last,
            last + 1
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::{Rig, args};

    fn rig() -> Rig {
        Rig::new().with_file("/work/a.txt", "one\ntwo\nthree\n")
    }

    #[test]
    fn reads_with_line_numbers_from_a_relative_path() {
        let rig = rig();
        let out = ReadFile
            .run(&rig.ctx(), &args(r#"{"path":"a.txt"}"#))
            .unwrap();
        assert_eq!(out, "     1\tone\n     2\ttwo\n     3\tthree");
    }

    #[test]
    fn offset_and_limit_select_lines_and_say_what_is_left() {
        let rig = rig();
        let out = ReadFile
            .run(
                &rig.ctx(),
                &args(r#"{"path":"a.txt","offset":2,"limit":1}"#),
            )
            .unwrap();
        assert_eq!(
            out,
            "     2\ttwo\n... 1 more lines; call again with offset 3"
        );
    }

    #[test]
    fn an_offset_past_the_end_is_an_error() {
        let rig = rig();
        let err = ReadFile
            .run(&rig.ctx(), &args(r#"{"path":"a.txt","offset":9}"#))
            .unwrap_err();
        assert!(err.contains("has 3 lines"));
    }

    #[test]
    fn a_missing_file_reports_the_resolved_path() {
        let rig = rig();
        let err = ReadFile
            .run(&rig.ctx(), &args(r#"{"path":"b.txt"}"#))
            .unwrap_err();
        assert!(err.contains("/work/b.txt"));
    }

    #[test]
    fn an_empty_path_says_what_to_pass() {
        let rig = rig();
        let err = ReadFile
            .run(&rig.ctx(), &args(r#"{"path":""}"#))
            .unwrap_err();
        assert!(err.contains("non-empty"));
    }

    #[test]
    fn is_read_only_and_exposes_its_path() {
        assert!(ReadFile.read_only());
        assert_eq!(ReadFile.paths(&args(r#"{"path":"a.txt"}"#)), vec!["a.txt"]);
    }
}
