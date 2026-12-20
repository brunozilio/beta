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
const FUEL: usize = 4_000_000_000;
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
    let inside = format!("{}/", ctx.files.real(&place).trim_end_matches('/'));
    let context = context(input)?;
    let multiline = args::flag(input, "multiline");
    let mut shown = Vec::new();
    let mut fuel = FUEL;
    for path in entries {
        if ctx.front.cancelled() {
            return Err("the search was interrupted by the person".to_string());
        }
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
        let hits = found::lines_matching(&text, regex, multiline, &mut fuel)?;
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
mod tests;
