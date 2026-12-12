mod declarations;
mod rank;
mod render;
mod stacks;

use super::args;
use super::walk::{looks_binary, readable};
use declarations::Declaration;
use json::Value;
use json::schema::{Schema, optional};
use sdk::ports::Files;
use sdk::{Tool, ToolCtx};

const DEFAULT_TOKENS: usize = 2_000;
const MIN_TOKENS: usize = 200;
const MAX_TOKENS: usize = 20_000;
const CHARS_PER_TOKEN: usize = 4;
const MAX_FILES: usize = 3_000;
const MAX_FILE_BYTES: usize = 256_000;
const MAX_DEPTH: usize = 20;

pub struct Source {
    pub path: String,
    pub declarations: Vec<Declaration>,
    pub text: String,
}

pub struct RepoMap;

impl Tool for RepoMap {
    fn name(&self) -> &'static str {
        "repo_map"
    }

    fn description(&self) -> &'static str {
        "Map of the repository to start from when you do not know the code: the files the rest of the code refers to most come first (PageRank over which file mentions a name another file declares), each with its declarations and their line numbers, signatures only. Reads Rust, Java, Kotlin, JavaScript, TypeScript, Go, Python and C#; follows .gitignore. Paths are relative to the project root. focus ranks around the paths or names you are working on."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            optional(
                "folder",
                Schema::String,
                "Folder to map (default: the project root)",
            ),
            optional(
                "focus",
                Schema::String,
                "Paths or names to rank around, separated by commas or spaces",
            ),
            optional(
                "tokens",
                Schema::Integer,
                "Size of the map in tokens (default 2000, from 200 to 20000)",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let folder = args::resolve(
            ctx.root,
            input.get("folder").and_then(Value::as_str).unwrap_or("."),
        );
        let tokens = args::count(input, "tokens")?
            .unwrap_or(DEFAULT_TOKENS)
            .clamp(MIN_TOKENS, MAX_TOKENS);
        let focus = terms(ctx.root, input.get("focus").and_then(Value::as_str));
        let (sources, mut notes) = gather(ctx, &folder)?;
        if sources.is_empty() {
            return Ok(format!(
                "No Rust, Java, Kotlin, JavaScript, TypeScript, Go, Python or C# files under {folder}."
            ));
        }
        let ranking = rank::rank(&sources, &focus);
        if !focus.is_empty() && !ranking.focused {
            notes.push("focus matched no file or declaration, so the map is not focused.".into());
        }
        let shown: Vec<&Source> = ranking
            .order
            .iter()
            .filter_map(|index| sources.get(*index))
            .filter(|source| !source.declarations.is_empty())
            .collect();
        Ok(render::fit(&shown, tokens * CHARS_PER_TOKEN, &notes))
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "folder")
    }
}

fn terms(root: &str, focus: Option<&str>) -> Vec<String> {
    let inside = format!("{}/", root.trim_end_matches('/'));
    focus
        .unwrap_or_default()
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(|term| term.strip_prefix(&inside).unwrap_or(term))
        .map(|term| term.trim_start_matches("./").trim_end_matches('/'))
        .filter(|term| !term.is_empty())
        .map(str::to_string)
        .collect()
}

fn gather(ctx: &ToolCtx, folder: &str) -> Result<(Vec<Source>, Vec<String>), String> {
    let inside = format!("{}/", ctx.root.trim_end_matches('/'));
    let mut paths: Vec<String> = readable(ctx.files, ctx.root, folder, MAX_DEPTH)?
        .into_iter()
        .filter(|entry| declarations::supported(&entry.path))
        .map(|entry| entry.path)
        .collect();
    let mut notes = Vec::new();
    if paths.len() > MAX_FILES {
        notes.push(format!(
            "Mapped the first {MAX_FILES} of {} source files; pass a narrower folder.",
            paths.len()
        ));
        paths.truncate(MAX_FILES);
    }
    let mut sources = Vec::new();
    let mut large = 0;
    for path in paths {
        let Ok(text) = ctx.files.read(&path) else {
            continue;
        };
        if text.len() > MAX_FILE_BYTES {
            large += 1;
            continue;
        }
        if looks_binary(&text) {
            continue;
        }
        sources.push(Source {
            path: path.strip_prefix(&inside).unwrap_or(&path).to_string(),
            declarations: declarations::extract(&path, &text),
            text,
        });
    }
    if large > 0 {
        notes.push(format!(
            "Skipped {large} files over {} KB; grep or read_file them.",
            MAX_FILE_BYTES / 1_000
        ));
    }
    Ok((sources, notes))
}

pub(crate) fn outline(path: &str, text: &str) -> Vec<(String, String)> {
    declarations::extract(path, text)
        .into_iter()
        .filter_map(|found| Some((found.text, found.name?)))
        .collect()
}

pub fn declared(files: &dyn Files, root: &str, path: &str) -> Vec<String> {
    let outside = path.starts_with('/') || path.split('/').any(|part| part == "..");
    if outside || !declarations::supported(path) {
        return Vec::new();
    }
    let full = format!("{}/{path}", root.trim_end_matches('/'));
    let Ok(text) = files.read(&full) else {
        return Vec::new();
    };
    if text.len() > MAX_FILE_BYTES || looks_binary(&text) {
        return Vec::new();
    }
    let mut names: Vec<String> = Vec::new();
    for name in declarations::extract(path, &text)
        .into_iter()
        .filter_map(|each| each.name)
    {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::{Rig, args};

    fn rig() -> Rig {
        Rig::new()
            .with_file("/work/.gitignore", "build/\n")
            .with_file(
                "/work/src/main/java/com/acme/Order.java",
                "package com.acme;\n\npublic class Order {\n    public long total() {\n        return 0;\n    }\n}\n",
            )
            .with_file(
                "/work/src/main/java/com/acme/Checkout.java",
                "package com.acme;\n\npublic class Checkout {\n    public void pay(Order order) {\n        order.total();\n    }\n}\n",
            )
            .with_file(
                "/work/web/cypress/e2e/cart.cy.ts",
                "describe('cart', () => {\n  it('pays', () => {\n    cy.payByCard();\n  });\n});\n",
            )
            .with_file(
                "/work/web/cypress/support/commands.ts",
                "Cypress.Commands.add('payByCard', () => {\n  cy.get('#card').click();\n});\n",
            )
            .with_file(
                "/work/build/generated/Order.java",
                "public class Order {}\n",
            )
            .with_file("/work/README.md", "# Shop\n")
    }

    #[test]
    fn the_map_ranks_the_referenced_files_first_and_skips_ignored_ones() {
        let out = RepoMap.run(&rig().ctx(), &args("{}")).unwrap();
        let files: Vec<&str> = out.lines().filter(|line| !line.starts_with(' ')).collect();
        assert_eq!(
            files,
            vec![
                "src/main/java/com/acme/Order.java",
                "web/cypress/support/commands.ts",
                "src/main/java/com/acme/Checkout.java",
            ]
        );
        assert!(out.contains("  3: public class Order\n  4:     public long total()"));
        assert!(!out.contains("build/"));
    }

    #[test]
    fn a_focus_puts_its_file_first() {
        let input = args(r#"{"focus":"/work/src/main/java/com/acme/Checkout.java"}"#);
        let out = RepoMap.run(&rig().ctx(), &input).unwrap();
        assert!(
            out.starts_with("src/main/java/com/acme/Checkout.java\n"),
            "{out}"
        );
    }

    #[test]
    fn a_focus_that_matches_nothing_says_so() {
        let out = RepoMap
            .run(&rig().ctx(), &args(r#"{"focus":"Nothing"}"#))
            .unwrap();
        assert!(out.ends_with("so the map is not focused."));
    }

    #[test]
    fn the_map_fits_the_token_budget() {
        let mut rig = Rig::new();
        for index in 0..300 {
            let text = format!("def handler_{index}(request, response, context):\n    pass\n");
            rig = rig.with_file(&format!("/work/app/module_{index}.py"), &text);
        }
        let out = RepoMap.run(&rig.ctx(), &args(r#"{"tokens":200}"#)).unwrap();
        assert!(out.len() <= 200 * CHARS_PER_TOKEN, "{}", out.len());
        assert!(out.contains("more files ranked lower"));
    }

    #[test]
    fn files_that_hold_credentials_are_never_read() {
        let rig = Rig::new()
            .with_file("/work/app.py", "def handler():\n    pass\n")
            .with_file("/work/deploy/signing.key", "def leaked():\n")
            .with_file("/work/.aws/lambda.py", "def aws_secret():\n    pass\n");
        let out = RepoMap.run(&rig.ctx(), &args("{}")).unwrap();
        assert!(out.contains("def handler()"), "{out}");
        assert!(
            !out.contains("leaked") && !out.contains("aws_secret"),
            "{out}"
        );
    }

    #[test]
    fn a_folder_without_source_files_says_so() {
        let rig = Rig::new().with_file("/work/notes.md", "hello\n");
        let out = RepoMap.run(&rig.ctx(), &args("{}")).unwrap();
        assert!(out.starts_with("No Rust, Java"));
    }

    #[test]
    fn is_read_only_and_declares_its_folder() {
        assert!(RepoMap.read_only());
        assert_eq!(RepoMap.paths(&args(r#"{"folder":"src"}"#)), vec!["src"]);
    }

    #[test]
    fn declared_names_a_file_s_declarations_once_and_refuses_paths_outside() {
        let rig = rig();
        let files = &rig.files;
        assert_eq!(
            declared(files, "/work", "src/main/java/com/acme/Order.java"),
            vec!["Order", "total"]
        );
        assert!(declared(files, "/work", "README.md").is_empty());
        assert!(declared(files, "/work", "../etc/Order.java").is_empty());
        assert!(declared(files, "/work", "missing.rs").is_empty());
    }
}
