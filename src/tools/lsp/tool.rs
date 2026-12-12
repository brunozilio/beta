use super::Servers;
use super::calls;
use super::format::{self, Sources, listed};
use super::server::Server;
use super::target::{Wanted, at, document, resolve};
use crate::tools::args;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

const OPERATIONS: [&str; 9] = [
    "goToDefinition",
    "findReferences",
    "hover",
    "documentSymbol",
    "workspaceSymbol",
    "goToImplementation",
    "prepareCallHierarchy",
    "incomingCalls",
    "outgoingCalls",
];
const LOCATIONS: usize = 50;
const SYMBOLS: usize = 100;

pub struct CodeNav {
    pub servers: Servers,
}

fn symbols(
    ctx: &ToolCtx,
    server: &mut Server,
    method: &str,
    params: Value,
) -> Result<String, String> {
    let found = server.ask(ctx, method, params)?;
    Ok(format::symbols(
        &mut Sources::new(ctx.files, ctx.root),
        &listed(&found),
        SYMBOLS,
    ))
}

fn act(
    ctx: &ToolCtx,
    server: &mut Server,
    operation: &str,
    wanted: &Wanted,
    query: Option<&str>,
) -> Result<String, String> {
    match operation {
        "documentSymbol" => {
            let path = wanted.path.unwrap_or_default();
            let uri = server.sync(ctx, path)?;
            let params = Value::Object(vec![("textDocument".into(), document(&uri))]);
            return symbols(ctx, server, "textDocument/documentSymbol", params);
        }
        "workspaceSymbol" => {
            let query =
                query.ok_or("workspaceSymbol needs query, the symbol name or part of it")?;
            let params = Value::Object(vec![("query".into(), Value::String(query.into()))]);
            return symbols(ctx, server, "workspace/symbol", params);
        }
        _ => {}
    }
    let target = resolve(ctx, server, wanted)?;
    let method = match operation {
        "goToDefinition" => "textDocument/definition",
        "findReferences" => "textDocument/references",
        "hover" => "textDocument/hover",
        "goToImplementation" => "textDocument/implementation",
        "prepareCallHierarchy" => {
            let items = calls::prepared(ctx, server, &target)?;
            return Ok(calls::shown(ctx, &items));
        }
        "incomingCalls" => return calls::calls(ctx, server, &target, true),
        "outgoingCalls" => return calls::calls(ctx, server, &target, false),
        other => {
            return Err(format!(
                "{other} is not an operation; use one of {}",
                OPERATIONS.join(", ")
            ));
        }
    };
    let mut params = at(&target);
    if operation == "findReferences" {
        let context = Value::Object(vec![("includeDeclaration".into(), Value::Bool(true))]);
        params.push(("context".into(), context));
    }
    let answer = server.ask(ctx, method, Value::Object(params))?;
    if operation == "hover" {
        return Ok(format::hover(&answer));
    }
    Ok(format::locations(
        &mut Sources::new(ctx.files, ctx.root),
        &listed(&answer),
        LOCATIONS,
    ))
}

impl Tool for CodeNav {
    fn name(&self) -> &'static str {
        "LSP"
    }

    fn description(&self) -> &'static str {
        "Ask the language server about code instead of searching its text. Operations: goToDefinition (where a symbol is defined), findReferences (every place that uses it, its declaration included), hover (its type and documentation), documentSymbol (the symbols of a file), workspaceSymbol (symbols matching query across the workspace), goToImplementation (the implementations of an interface or abstract method), prepareCallHierarchy (the function or method at a position), incomingCalls (the functions that call it) and outgoingCalls (the functions it calls). Every operation takes filePath, line and character, counted from 1 as editors show them; workspaceSymbol also takes query. Answers are path:line:col with the source line. A server must be configured for the file type."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "operation",
                Schema::Choice(&OPERATIONS),
                "The LSP operation to perform",
            ),
            required(
                "filePath",
                Schema::String,
                "The absolute or relative path to the file",
            ),
            required(
                "line",
                Schema::Integer,
                "The line number (1-based, as shown in editors)",
            ),
            required(
                "character",
                Schema::Integer,
                "The character offset (1-based, as shown in editors)",
            ),
            optional(
                "query",
                Schema::String,
                "The symbol name or part of it to search for (workspaceSymbol only); always give it there",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "filePath")
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let operation = args::filled(input, "operation")?;
        let path = args::path(ctx, input, "filePath")?;
        let wanted = Wanted {
            path: Some(&path),
            line: args::count(input, "line")?,
            column: args::count(input, "character")?,
        };
        let query = input
            .get("query")
            .and_then(Value::as_str)
            .filter(|query| !query.trim().is_empty());
        self.servers.on(ctx, wanted.path, |server| {
            act(ctx, server, operation, &wanted, query)
        })
    }
}

#[cfg(test)]
mod tests;
