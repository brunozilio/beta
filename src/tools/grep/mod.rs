mod found;

use super::args;
use super::glob::Glob;
use super::walk::{looks_binary, readable};
use found::Context;
use json::Value;
use json::schema::{Schema, optional, required};
use regex::Regex;
use sdk::{Tool, ToolCtx};

const MAX_ENTRIES: usize = 250;
const MAX_DEPTH: usize = 20;
const MODES: &[&str] = &["content", "files_with_matches", "count"];

pub struct Grep;

impl Tool for Grep {
    fn name(&self) -> &'static str {
        "Grep"
    }

    fn description(&self) -> &'static str {
        "Search file contents with a regular expression. output_mode is files_with_matches by default (the paths of the files that match), content (the matching lines, with -n line numbers and -A/-B/-C context lines) or count (matches per file). Supports . [a-z] [^a-z] \\d \\w \\s (and \\D \\W \\S), \\b, ^ $, * + ? {m,n}, | and ( ); escape other special characters with \\. Narrow it with path, glob (file names like *.java or *.{ts,tsx}) or type (js, ts, py, rust, java, go...); multiline lets a pattern span lines. head_limit and offset page through a long result. Skips binary files, files that usually hold credentials (.env, keys), .git, target, node_modules and what the .gitignore files ignore."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "pattern",
                Schema::String,
                "The regular expression pattern to search for in file contents",
            ),
            optional(
                "path",
                Schema::String,
                "File or folder to search in, absolute or relative to the project root (default: the project root)",
            ),
            optional(
                "glob",
                Schema::String,
                "Glob pattern to filter files (e.g. *.js, *.{ts,tsx})",
            ),
            optional(
                "type",
                Schema::String,
                "File type to search (e.g. js, py, rust, go, java)",
            ),
            optional(
                "output_mode",
                Schema::Choice(MODES),
                "content shows matching lines, files_with_matches shows file paths (the default), count shows match counts",
            ),
            optional("-i", Schema::Boolean, "Case insensitive search"),
            optional(
                "-n",
                Schema::Boolean,
                "Show line numbers in content mode (default true)",
            ),
            optional(
                "-A",
                Schema::Integer,
                "Lines to show after each match, in content mode",
            ),
            optional(
                "-B",
                Schema::Integer,
                "Lines to show before each match, in content mode",
            ),
            optional(
                "-C",
                Schema::Integer,
                "Lines to show before and after each match, in content mode",
            ),
            optional("multiline", Schema::Boolean, "Let a pattern span lines"),
            optional(
                "head_limit",
                Schema::Integer,
                "Show only the first N entries (lines, files or counts)",
            ),
            optional(
                "offset",
                Schema::Integer,
                "Skip the first N entries before head_limit applies",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let pattern = args::filled(input, "pattern")?;
        let regex = Regex::new(pattern, args::flag(input, "-i")).map_err(|problem| {
            format!("pattern is not a valid regular expression: {problem}; escape special characters with \\")
        })?;
        let mode = input
            .get("output_mode")
            .and_then(Value::as_str)
            .unwrap_or("files_with_matches");
        let entries = searched(ctx, input, &regex, mode)?;
        paged(entries, input, pattern)
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "path")
    }
}

fn context(input: &Value) -> Result<Context, String> {
    let around = args::count(input, "-C")?.unwrap_or(0);
    Ok(Context {
        before: args::count(input, "-B")?.unwrap_or(around),
        after: args::count(input, "-A")?.unwrap_or(around),
        numbered: !matches!(input.get("-n"), Some(Value::Bool(false))),
    })
}

fn wanted(input: &Value, relative: &str) -> Result<bool, String> {
    if let Some(glob) = input.get("glob").and_then(Value::as_str)
        && !Glob::new(glob)?.matches(relative)
    {
        return Ok(false);
    }
    match input.get("type").and_then(Value::as_str) {
        Some(kind) => found::of_type(kind, relative),
        None => Ok(true),
    }
}

fn searched(
    ctx: &ToolCtx,
    input: &Value,
    regex: &Regex,
    mode: &str,
) -> Result<Vec<String>, String> {
    let place = args::resolve(
        ctx.root,
        input.get("path").and_then(Value::as_str).unwrap_or("."),
    );
    let single = ctx.files.read(&place).is_ok() && ctx.files.list(&place).is_err();
    let entries: Vec<String> = match single {
        true => vec![place.clone()],
        false => readable(ctx.files, ctx.root, &place, MAX_DEPTH)?
            .into_iter()
            .map(|entry| entry.path)
            .collect(),
    };
    let inside = format!("{}/", place.trim_end_matches('/'));
    let context = context(input)?;
    let multiline = args::flag(input, "multiline");
    let mut shown = Vec::new();
    for path in entries {
        let relative = path.strip_prefix(&inside).unwrap_or(&path);
        if !single && !wanted(input, relative)? {
            continue;
        }
        let Ok(text) = ctx.files.read(&path) else {
            continue;
        };
        if looks_binary(&text) {
            continue;
        }
        let hits = found::lines_matching(&text, regex, multiline);
        if hits.is_empty() {
            continue;
        }
        match mode {
            "content" => shown.extend(found::content(&path, &text, &hits, &context)),
            "count" => shown.push(format!("{path}:{}", hits.len())),
            _ => shown.push(path),
        }
    }
    Ok(shown)
}

fn paged(entries: Vec<String>, input: &Value, pattern: &str) -> Result<String, String> {
    if entries.is_empty() {
        return Ok(format!("No matches for {pattern:?}"));
    }
    let offset = args::count(input, "offset")?.unwrap_or(0);
    let limit = args::count(input, "head_limit")?
        .unwrap_or(MAX_ENTRIES)
        .min(MAX_ENTRIES);
    let total = entries.len();
    let mut lines: Vec<String> = entries.into_iter().skip(offset).take(limit).collect();
    let shown = offset + lines.len();
    if shown < total {
        lines.push(format!(
            "... {} more entries; pass offset {shown} to see them, or narrow the pattern, path, glob or type",
            total - shown
        ));
    }
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::{Rig, args};

    fn rig() -> Rig {
        Rig::new()
            .with_file("/work/a.rs", "fn Main() {}\nlet x = 1;\n")
            .with_file("/work/src/b.rs", "// main entry\n")
            .with_file("/work/target/c.rs", "main\n")
    }

    fn found(rig: &Rig, input: &str) -> String {
        Grep.run(&rig.ctx(), &args(input)).unwrap()
    }

    #[test]
    fn by_default_it_lists_the_files_that_match() {
        assert_eq!(found(&rig(), r#"{"pattern":"main"}"#), "/work/src/b.rs");
        assert_eq!(
            found(&rig(), r#"{"pattern":"main","-i":true}"#),
            "/work/a.rs\n/work/src/b.rs"
        );
    }

    #[test]
    fn content_prints_path_line_and_text_and_count_prints_counts() {
        let rig = rig();
        assert_eq!(
            found(&rig, r#"{"pattern":"main","output_mode":"content"}"#),
            "/work/src/b.rs:1:// main entry"
        );
        assert_eq!(
            found(
                &rig,
                r#"{"pattern":"main","output_mode":"content","-n":false}"#
            ),
            "/work/src/b.rs:// main entry"
        );
        assert_eq!(
            found(&rig, r#"{"pattern":"\\w","output_mode":"count"}"#),
            "/work/a.rs:2\n/work/src/b.rs:1"
        );
    }

    #[test]
    fn a_path_glob_or_type_narrows_the_search() {
        let rig = Rig::new()
            .with_file("/work/src/A.java", "class A {}\n")
            .with_file("/work/web/a.ts", "class B {}\n")
            .with_file("/work/web/b.tsx", "class C {}\n");
        assert_eq!(
            found(&rig, r#"{"pattern":"class","glob":"*.java"}"#),
            "/work/src/A.java"
        );
        assert_eq!(
            found(&rig, r#"{"pattern":"class","glob":"*.{ts,tsx}"}"#)
                .lines()
                .count(),
            2
        );
        assert_eq!(
            found(&rig, r#"{"pattern":"class","type":"ts"}"#)
                .lines()
                .count(),
            2
        );
        assert_eq!(
            found(&rig, r#"{"pattern":"class","path":"web/b.tsx"}"#),
            "/work/web/b.tsx"
        );
        assert_eq!(
            found(&rig, r#"{"pattern":"class","path":"src"}"#),
            "/work/src/A.java"
        );
    }

    #[test]
    fn an_invalid_pattern_says_how_to_escape() {
        let err = Grep
            .run(&rig().ctx(), &args(r#"{"pattern":"call("}"#))
            .unwrap_err();
        assert!(err.contains("escape special characters"), "{err}");
    }

    #[test]
    fn binary_ignored_and_credential_files_are_skipped() {
        let rig = Rig::new()
            .with_file("/work/.gitignore", "build/\n")
            .with_file("/work/build/Gen.java", "token\n")
            .with_file("/work/lib.jar", "token\0\u{1}")
            .with_file("/work/.env", "token=s3cret\n")
            .with_file("/work/Main.java", "token\n");
        assert_eq!(found(&rig, r#"{"pattern":"token"}"#), "/work/Main.java");
    }

    #[test]
    fn a_long_result_is_paged_with_head_limit_and_offset() {
        let rig = Rig::new().with_file("/work/big.txt", &"hit\n".repeat(300));
        let all = found(&rig, r#"{"pattern":"hit","output_mode":"content"}"#);
        assert_eq!(all.lines().count(), 251);
        assert!(all.ends_with("... 50 more entries; pass offset 250 to see them, or narrow the pattern, path, glob or type"));
        let page = found(
            &rig,
            r#"{"pattern":"hit","output_mode":"content","offset":298,"head_limit":5}"#,
        );
        assert_eq!(page, "/work/big.txt:299:hit\n/work/big.txt:300:hit");
    }

    #[test]
    fn an_empty_pattern_says_what_to_pass() {
        let err = Grep
            .run(&rig().ctx(), &args(r#"{"pattern":""}"#))
            .unwrap_err();
        assert!(err.contains("non-empty"));
        assert!(Grep.read_only());
    }
}
