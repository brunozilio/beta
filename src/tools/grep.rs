use super::{args, walk::walk};
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

const MAX_MATCHES: usize = 100;
const MAX_DEPTH: usize = 20;

pub struct Grep;

impl Tool for Grep {
    fn name(&self) -> &'static str {
        "grep"
    }

    fn description(&self) -> &'static str {
        "Search file contents for a plain substring (not a regex). Prints path:line:text."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("pattern", Schema::String, "Plain text to look for"),
            optional(
                "folder",
                Schema::String,
                "Folder to search (default: the project root)",
            ),
            optional(
                "case_insensitive",
                Schema::Boolean,
                "Ignore upper and lower case",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let pattern = args::filled(input, "pattern")?;
        let folder = args::resolve(
            ctx.root,
            input.get("folder").and_then(Value::as_str).unwrap_or("."),
        );
        let ignore_case = args::flag(input, "case_insensitive");
        let mut found = Vec::new();
        for entry in walk(ctx.files, &folder, MAX_DEPTH)?
            .iter()
            .filter(|e| !e.folder)
        {
            if let Ok(text) = ctx.files.read(&entry.path) {
                found.extend(matches(&entry.path, &text, pattern, ignore_case));
            }
        }
        Ok(report(found, pattern))
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "folder")
    }
}

fn matches(path: &str, text: &str, pattern: &str, ignore_case: bool) -> Vec<String> {
    let needle = fold(pattern, ignore_case);
    text.lines()
        .enumerate()
        .filter(|(_, line)| fold(line, ignore_case).contains(&needle))
        .map(|(index, line)| format!("{path}:{}:{line}", index + 1))
        .collect()
}

fn fold(text: &str, ignore_case: bool) -> String {
    if ignore_case {
        text.to_lowercase()
    } else {
        text.to_string()
    }
}

fn report(found: Vec<String>, pattern: &str) -> String {
    if found.is_empty() {
        return format!("No matches for {pattern:?}");
    }
    let extra = found.len().saturating_sub(MAX_MATCHES);
    let mut lines: Vec<String> = found.into_iter().take(MAX_MATCHES).collect();
    if extra > 0 {
        lines.push(format!(
            "... {extra} more matches; narrow the pattern or the folder"
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::{Rig, args};

    fn rig() -> Rig {
        Rig::new()
            .with_file("/work/a.rs", "fn Main() {}\nlet x = 1;\n")
            .with_file("/work/src/b.rs", "// main entry\n")
            .with_file("/work/target/c.rs", "main\n")
    }

    #[test]
    fn prints_path_line_and_text_in_path_order() {
        let out = Grep
            .run(&rig().ctx(), &args(r#"{"pattern":"main"}"#))
            .unwrap();
        assert_eq!(out, "/work/src/b.rs:1:// main entry");
    }

    #[test]
    fn case_insensitive_finds_other_casings() {
        let out = Grep
            .run(
                &rig().ctx(),
                &args(r#"{"pattern":"main","case_insensitive":true}"#),
            )
            .unwrap();
        assert_eq!(
            out,
            "/work/a.rs:1:fn Main() {}\n/work/src/b.rs:1:// main entry"
        );
    }

    #[test]
    fn a_folder_limits_the_search() {
        let out = Grep
            .run(&rig().ctx(), &args(r#"{"pattern":"x","folder":"src"}"#))
            .unwrap();
        assert!(out.starts_with("No matches"));
    }

    #[test]
    fn the_pattern_is_plain_text_not_a_regex() {
        let out = Grep
            .run(&rig().ctx(), &args(r#"{"pattern":"m.in"}"#))
            .unwrap();
        assert!(out.starts_with("No matches"));
    }

    #[test]
    fn output_is_capped_with_a_count_of_the_rest() {
        let text = "hit\n".repeat(130);
        let rig = Rig::new().with_file("/work/big.txt", &text);
        let out = Grep.run(&rig.ctx(), &args(r#"{"pattern":"hit"}"#)).unwrap();
        assert_eq!(out.lines().count(), 101);
        assert!(out.ends_with("... 30 more matches; narrow the pattern or the folder"));
    }

    #[test]
    fn an_empty_pattern_says_what_to_pass() {
        let err = Grep
            .run(&rig().ctx(), &args(r#"{"pattern":""}"#))
            .unwrap_err();
        assert!(err.contains("non-empty"));
    }

    #[test]
    fn is_read_only() {
        assert!(Grep.read_only());
    }
}
