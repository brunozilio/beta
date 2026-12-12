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
mod tests {
    use super::*;
    use crate::tools::lsp::config::Entry;
    use crate::tools::lsp::testing::{Machine, entry};
    use testkit::args;

    const SOURCE: &str = "class Shop {\n    void pay() {\n        total();\n    }\n    int total() { return 1; }\n}\n";

    fn nav(entries: Vec<Entry>) -> CodeNav {
        CodeNav {
            servers: Servers::new(entries),
        }
    }

    fn machine() -> Machine {
        let machine = Machine::default();
        machine.file("/work/src/Shop.java", SOURCE);
        machine.wire.answers("initialize", r#"{"capabilities":{}}"#);
        machine
    }

    fn asked(machine: &Machine, method: &str) -> String {
        let sent = machine.wire.sent();
        let mark = format!(r#""method":"{method}""#);
        sent.into_iter()
            .find(|each| each.contains(&mark))
            .unwrap_or_default()
    }

    fn call(operation: &str, line: usize, character: usize) -> Value {
        args(&format!(
            r#"{{"operation":"{operation}","filePath":"src/Shop.java","line":{line},"character":{character}}}"#
        ))
    }

    #[test]
    fn go_to_definition_from_a_position_points_at_the_declaration() {
        let machine = machine();
        machine.wire.answers(
            "textDocument/definition",
            r#"[{"uri":"file:///work/src/Shop.java","range":{"start":{"line":4,"character":8},"end":{}}}]"#,
        );
        let out = nav(vec![entry("java", ".java")])
            .run(&machine.ctx(), &call("goToDefinition", 3, 9))
            .unwrap();
        assert_eq!(out, "src/Shop.java:5:9  int total() { return 1; }");
        assert!(
            asked(&machine, "textDocument/definition")
                .contains(r#""position":{"line":2,"character":8}"#)
        );
        assert!(asked(&machine, "textDocument/didOpen").contains(r#""languageId":"java""#));
    }

    #[test]
    fn references_include_the_declaration_and_are_capped() {
        let machine = machine();
        let one =
            r#"{"uri":"file:///work/src/Shop.java","range":{"start":{"line":2,"character":8}}}"#;
        let many = format!("[{}]", vec![one; 52].join(","));
        machine.wire.answers("textDocument/references", &many);
        let out = nav(vec![entry("java", ".java")])
            .run(&machine.ctx(), &call("findReferences", 5, 9))
            .unwrap();
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[0], "src/Shop.java:3:9  total();");
        assert_eq!(lines.len(), 51);
        assert!(
            asked(&machine, "textDocument/references").contains(r#""includeDeclaration":true"#)
        );
    }

    #[test]
    fn symbols_of_a_file_and_of_the_workspace_and_hover_are_compact() {
        let machine = machine();
        machine.wire.answers(
            "textDocument/documentSymbol",
            r#"[{"name":"Shop","kind":5,"selectionRange":{"start":{"line":0,"character":6}},"children":[{"name":"pay()","kind":6,"selectionRange":{"start":{"line":1,"character":9}}}]}]"#,
        );
        machine.wire.answers(
            "workspace/symbol",
            r#"[{"name":"total()","kind":6,"location":{"uri":"file:///work/src/Shop.java","range":{"start":{"line":4,"character":8}}}}]"#,
        );
        machine.wire.answers(
            "textDocument/hover",
            r#"{"contents":{"kind":"plaintext","value":"void Shop.pay()"}}"#,
        );
        let tool = nav(vec![entry("java", ".java")]);
        let ctx = machine.ctx();
        let run = |input: Value| tool.run(&ctx, &input).unwrap();
        assert_eq!(
            run(call("documentSymbol", 1, 1)),
            "1 class Shop\n  2 method pay()"
        );
        let mut search = call("workspaceSymbol", 1, 1);
        if let Value::Object(fields) = &mut search {
            fields.push(("query".into(), Value::String("total".into())));
        }
        assert_eq!(run(search), "src/Shop.java:5:9 method total()");
        assert_eq!(run(call("hover", 2, 10)), "void Shop.pay()");
        assert!(
            asked(&machine, "textDocument/hover")
                .contains(r#""position":{"line":1,"character":9}"#)
        );
        let missing = tool.run(&ctx, &call("workspaceSymbol", 1, 1)).unwrap_err();
        assert!(missing.contains("workspaceSymbol needs query"));
    }

    #[test]
    fn implementations_and_both_sides_of_a_call_are_listed() {
        let machine = machine();
        let item = r#"{"name":"total()","kind":6,"uri":"file:///work/src/Shop.java","range":{"start":{"line":4,"character":4}},"selectionRange":{"start":{"line":4,"character":8}}}"#;
        let caller = r#"{"name":"pay()","kind":6,"uri":"file:///work/src/Shop.java","range":{"start":{"line":1,"character":4}},"selectionRange":{"start":{"line":1,"character":9}}}"#;
        machine.wire.answers(
            "textDocument/implementation",
            r#"[{"uri":"file:///work/src/Shop.java","range":{"start":{"line":4,"character":8}}}]"#,
        );
        machine
            .wire
            .answers("textDocument/prepareCallHierarchy", &format!("[{item}]"));
        machine.wire.answers(
            "callHierarchy/incomingCalls",
            &format!(r#"[{{"from":{caller},"fromRanges":[]}}]"#),
        );
        machine.wire.answers("callHierarchy/outgoingCalls", "[]");
        let tool = nav(vec![entry("java", ".java")]);
        let ctx = machine.ctx();
        let run = |operation: &str| tool.run(&ctx, &call(operation, 5, 9)).unwrap();
        assert_eq!(
            run("goToImplementation"),
            "src/Shop.java:5:9  int total() { return 1; }"
        );
        assert_eq!(
            run("prepareCallHierarchy"),
            "src/Shop.java:5:9 method total()"
        );
        assert_eq!(run("incomingCalls"), "src/Shop.java:2:10 method pay()");
        assert_eq!(run("outgoingCalls"), "nothing found");
        assert!(
            asked(&machine, "callHierarchy/incomingCalls").contains(r#""item":{"name":"total()""#)
        );
    }

    #[test]
    fn a_file_no_server_serves_or_a_line_outside_the_file_says_what_to_give() {
        let machine = machine();
        let tool = nav(vec![entry("java", ".java"), entry("python", ".py")]);
        let ctx = machine.ctx();
        let go = args(r#"{"operation":"goToDefinition","filePath":"a.go","line":1,"character":1}"#);
        let error = tool.run(&ctx, &go).unwrap_err();
        assert!(
            error.contains("no language server is configured for /work/a.go; LSP serves java (.java), python (.py)")
                || error.contains("no language server is configured for a.go; LSP serves java (.java), python (.py)"),
            "{error}"
        );
        let error = tool.run(&ctx, &call("hover", 9, 1)).unwrap_err();
        assert!(error.contains("line 9 is outside the file; it has 6 lines"));
    }

    #[test]
    fn a_server_that_stopped_is_started_again_on_the_next_call() {
        let machine = machine();
        machine.wire.ends();
        let tool = nav(vec![entry("java", ".java")]);
        let input = call("documentSymbol", 1, 1);
        assert!(tool.run(&machine.ctx(), &input).is_err());
        assert!(tool.run(&machine.ctx(), &input).is_err());
        assert_eq!(machine.opened.lock().unwrap().len(), 2);
    }

    #[test]
    fn the_tool_only_reads_declares_its_path_and_exists_only_when_configured() {
        let tool = nav(vec![entry("java", ".java")]);
        assert!(tool.read_only());
        let input = args(r#"{"operation":"hover","filePath":"../x.java","line":1,"character":1}"#);
        assert_eq!(tool.paths(&input), vec!["../x.java"]);
        assert!(crate::tools::lsp::tools(&Servers::default(), false).is_empty());
        assert_eq!(
            crate::tools::lsp::tools(&tool.servers, false)[0].name(),
            "LSP"
        );
        assert_eq!(
            crate::tools::lsp::tools(&Servers::default(), true)[0].name(),
            "LSP"
        );
    }
}
