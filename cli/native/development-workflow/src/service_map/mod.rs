mod clients;
mod config;
mod found;
mod handlers;
mod link;
mod literal;
mod messaging;
mod mounts;
mod paths;
mod render;
mod repositories;
mod routes;
mod scan;
mod setup;

use builtin::tools::args;
use json::Value;
use json::schema::{Schema, optional};
use link::Repository;
use repositories::{name, repositories};
use sdk::{Tool, ToolCtx};

const DEFAULT_TOKENS: usize = 3_000;
const MIN_TOKENS: usize = 500;
const MAX_TOKENS: usize = 20_000;
const CHARS_PER_TOKEN: usize = 4;
const MAX_FILES: usize = 20_000;
const MAX_FILE_BYTES: usize = 256_000;
const MAX_DEPTH: usize = 20;
const NOT_REPOSITORIES: [&str; 5] = ["node_modules", "target", "bin", "obj", "vendor"];
const TEST_FOLDERS: [&str; 10] = [
    "test",
    "tests",
    "__tests__",
    "spec",
    "e2e",
    "cypress",
    "testdata",
    "fixtures",
    "mocks",
    "__mocks__",
];
const TEST_ENDINGS: [&str; 12] = [
    "tests.rs",
    "testing.rs",
    "_test.rs",
    ".spec.ts",
    ".test.ts",
    ".spec.js",
    ".test.js",
    ".spec.tsx",
    ".test.tsx",
    "_test.go",
    "_test.py",
    "Tests.cs",
];

pub struct ServiceMap;

impl Tool for ServiceMap {
    fn name(&self) -> &'static str {
        "ServiceMap"
    }

    fn description(&self) -> &'static str {
        "How the applications of the workspace connect, one per git repository: the HTTP routes each exposes and calls, the topics, queues and message types it publishes and consumes, the addresses and variables that name another service, and the contracts declared in several repositories, matched across repositories, each connection marked read or inferred with file and line, and each repository's setup read from its files: branch and integration branch, AGENTS.md, build, formatters, linters, test frameworks and test count, mutation testing, hooks and pipeline, with the commands its build files imply when you pass repository. Covers Rust, Java, Kotlin, JavaScript/TypeScript, Go, Python and .NET, prefixes mounted elsewhere and paths kept in variables included, skips tests, follows .gitignore and reads the files on every call, so it is never stale. Start here before reading code to learn which services a change or an incident touches; pass repository to see one in full."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            optional(
                "folder",
                Schema::String,
                "Folder holding the repositories (default: the project root)",
            ),
            optional(
                "repository",
                Schema::String,
                "One repository to show in full, by its folder name",
            ),
            optional(
                "tokens",
                Schema::Integer,
                "Size of the answer in tokens (default 3000, from 500 to 20000)",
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
        let found = repositories(ctx.files, &folder);
        let mut notes = Vec::new();
        let mut items = Vec::new();
        let mut listed = Vec::new();
        let mut budget = MAX_FILES;
        for (index, path) in found.iter().enumerate() {
            let deeper: Vec<&String> = found
                .iter()
                .filter(|other| other.starts_with(&format!("{path}/")))
                .collect();
            let scanned = scan::scan(ctx, index, path, &deeper, &mut budget, &mut notes);
            items.extend(scanned.located);
            listed.push(Repository {
                name: name(ctx.root, path),
                stacks: scanned.stacks,
                setup: setup::read(ctx.files, path, &scanned.names, scanned.tests),
            });
        }
        let focus = match input.get("repository").and_then(Value::as_str) {
            Some(wanted) => Some(chosen(&listed, wanted)?),
            None => None,
        };
        let linked = link::link(&items, &listed);
        let shown = folder
            .strip_prefix(&format!("{}/", ctx.root.trim_end_matches('/')))
            .unwrap_or(&folder);
        let view = render::View {
            folder: shown,
            repositories: &listed,
            items: &items,
            linked: &linked,
            focus,
            notes: &notes,
        };
        Ok(render::render(&view, tokens * CHARS_PER_TOKEN))
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "folder")
    }
}

fn chosen(listed: &[Repository], wanted: &str) -> Result<usize, String> {
    let wanted = wanted.trim().trim_end_matches('/');
    let by_name = listed.iter().position(|repository| {
        repository.name == wanted || repository.name.rsplit('/').next() == Some(wanted)
    });
    by_name
        .or_else(|| {
            listed
                .iter()
                .position(|repository| link::key(&repository.name) == link::key(wanted))
        })
        .ok_or_else(|| {
            let names: Vec<&str> = listed
                .iter()
                .map(|repository| repository.name.as_str())
                .collect();
            format!(
                "no repository named {wanted}; the workspace holds {}",
                names.join(", ")
            )
        })
}

#[cfg(test)]
mod tests;
