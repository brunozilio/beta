use super::args;
use super::glob::Glob;
use super::walk::{looks_binary, readable};
use json::Value;
use json::schema::{Schema, optional, required};
use regex::{Regex, escape};
use sdk::{Tool, ToolCtx};

const MAX_MATCHES: usize = 100;
const MAX_DEPTH: usize = 20;

pub struct Grep;

impl Tool for Grep {
    fn name(&self) -> &'static str {
        "grep"
    }

    fn description(&self) -> &'static str {
        "Search file contents with a regular expression, line by line. Prints path:line:text. Supports . [a-z] [^a-z] \\d \\w \\s (and \\D \\W \\S), \\b, ^ $, * + ? {m,n}, | and ( ); escape other special characters with \\, or pass literal: true for plain text. Skips binary files, files that usually hold credentials (.env, keys), .git, target, node_modules and what the .gitignore files ignore. include limits the search to file names like *.java."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("pattern", Schema::String, "Regular expression to look for"),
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
            optional(
                "literal",
                Schema::Boolean,
                "Treat the pattern as plain text, not a regular expression",
            ),
            optional(
                "include",
                Schema::String,
                "Only files matching this glob, e.g. *.java, *.{ts,tsx} or src/**/*.py",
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
        let regex = compiled(pattern, input)?;
        let include = match input.get("include").and_then(Value::as_str) {
            Some(glob) => Some(Glob::new(glob)?),
            None => None,
        };
        let inside = format!("{}/", folder.trim_end_matches('/'));
        let mut found = Vec::new();
        for entry in readable(ctx.files, ctx.root, &folder, MAX_DEPTH)? {
            let relative = entry.path.strip_prefix(&inside).unwrap_or(&entry.path);
            if include.as_ref().is_some_and(|glob| !glob.matches(relative)) {
                continue;
            }
            if let Ok(text) = ctx.files.read(&entry.path)
                && !looks_binary(&text)
            {
                found.extend(matches(&entry.path, &text, &regex));
            }
        }
        Ok(report(found, pattern))
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "folder")
    }
}

fn compiled(pattern: &str, input: &Value) -> Result<Regex, String> {
    let ignore_case = args::flag(input, "case_insensitive");
    if args::flag(input, "literal") {
        return Regex::new(&escape(pattern), ignore_case);
    }
    Regex::new(pattern, ignore_case).map_err(|problem| {
        format!("pattern is not a valid regular expression: {problem}; or pass literal: true to search for the plain text")
    })
}

fn matches(path: &str, text: &str, regex: &Regex) -> Vec<String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| regex.is_match(line))
        .map(|(index, line)| format!("{path}:{}:{line}", index + 1))
        .collect()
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
    use testkit::{Rig, args};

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
    fn the_pattern_is_a_regular_expression() {
        let out = Grep
            .run(&rig().ctx(), &args(r#"{"pattern":"^fn \\w+\\(\\)"}"#))
            .unwrap();
        assert_eq!(out, "/work/a.rs:1:fn Main() {}");
    }

    #[test]
    fn literal_searches_for_the_plain_text() {
        let rig = Rig::new().with_file("/work/a.ts", "a.b(c)\naxb(c)\n");
        let out = Grep
            .run(&rig.ctx(), &args(r#"{"pattern":"a.b(c)","literal":true}"#))
            .unwrap();
        assert_eq!(out, "/work/a.ts:1:a.b(c)");
    }

    #[test]
    fn an_invalid_pattern_points_to_literal() {
        let err = Grep
            .run(&rig().ctx(), &args(r#"{"pattern":"call("}"#))
            .unwrap_err();
        assert!(err.contains("literal: true"), "{err}");
    }

    #[test]
    fn include_keeps_only_the_matching_file_names() {
        let rig = Rig::new()
            .with_file("/work/src/A.java", "class A {}\n")
            .with_file("/work/web/a.ts", "class B {}\n")
            .with_file("/work/web/b.tsx", "class C {}\n");
        let found = |include: &str| {
            let input = format!(r#"{{"pattern":"class","include":"{include}"}}"#);
            Grep.run(&rig.ctx(), &args(&input)).unwrap()
        };
        assert_eq!(found("*.java"), "/work/src/A.java:1:class A {}");
        assert_eq!(found("*.{ts,tsx}").lines().count(), 2);
        assert_eq!(found("web/*.tsx"), "/work/web/b.tsx:1:class C {}");
    }

    #[test]
    fn binary_files_and_ignored_files_are_skipped() {
        let rig = Rig::new()
            .with_file("/work/.gitignore", "build/\n")
            .with_file("/work/build/Gen.java", "token\n")
            .with_file("/work/lib.jar", "token\0\u{1}")
            .with_file("/work/Main.java", "token\n");
        let out = Grep
            .run(&rig.ctx(), &args(r#"{"pattern":"token"}"#))
            .unwrap();
        assert_eq!(out, "/work/Main.java:1:token");
    }

    #[test]
    fn files_that_hold_credentials_are_never_searched() {
        let rig = Rig::new()
            .with_file("/work/.env", "API_KEY=s3cret\n")
            .with_file("/work/.env.example", "API_KEY=\n")
            .with_file("/work/src/app.js", "process.env.API_KEY\n");
        let out = Grep
            .run(&rig.ctx(), &args(r#"{"pattern":"API_KEY"}"#))
            .unwrap();
        assert_eq!(
            out,
            "/work/.env.example:1:API_KEY=\n/work/src/app.js:1:process.env.API_KEY"
        );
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
