use super::args;
use json::Value;
use json::schema::{Schema, required};
use sdk::{Tool, ToolCtx};

pub struct ReadFile;

impl Tool for ReadFile {
    fn name(&self) -> &'static str {
        "read_file"
    }

    fn description(&self) -> &'static str {
        "Read a whole text file and return it with line numbers."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![required(
            "path",
            Schema::String,
            "File to read, relative to the project root",
        )])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let path = args::path(ctx, input, "path")?;
        let text = ctx.files.read(&path)?;
        Ok(numbered(&text))
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "path")
    }
}

fn numbered(text: &str) -> String {
    if text.lines().next().is_none() {
        return "(empty file)".into();
    }
    text.lines()
        .enumerate()
        .map(|(index, line)| format!("{:>6}\t{line}", index + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::{Rig, args};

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
    fn reads_the_whole_file_even_when_asked_for_a_part() {
        let text: String = (1..=3000).map(|n| format!("line {n}\n")).collect();
        let rig = Rig::new().with_file("/work/big.txt", &text);
        let out = ReadFile
            .run(
                &rig.ctx(),
                &args(r#"{"path":"big.txt","offset":2,"limit":1}"#),
            )
            .unwrap();
        assert_eq!(out.lines().count(), 3000);
        assert!(out.ends_with("  3000\tline 3000"));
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
