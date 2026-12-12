use super::Servers;
use super::format::{self, Sources, listed};
use super::server::Server;
use super::target::{Wanted, at, document, resolve};
use super::uri::inside;
use crate::tools::args;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

const ACTIONS: [&str; 5] = [
    "definition",
    "references",
    "symbols",
    "hover",
    "diagnostics",
];
const DEFINITIONS: usize = 20;
const REFERENCES: usize = 50;
const SYMBOLS: usize = 100;
const PROBLEMS: usize = 30;
const WARNINGS: usize = 2;

pub struct CodeNav {
    pub servers: Servers,
}

fn symbols(ctx: &ToolCtx, server: &mut Server, wanted: &Wanted) -> Result<String, String> {
    let found = match (wanted.path, wanted.symbol) {
        (Some(path), _) => {
            let uri = server.sync(ctx, path)?;
            let params = Value::Object(vec![("textDocument".into(), document(&uri))]);
            server.ask(ctx, "textDocument/documentSymbol", params)?
        }
        (None, Some(symbol)) => {
            let params = Value::Object(vec![("query".into(), Value::String(symbol.into()))]);
            server.ask(ctx, "workspace/symbol", params)?
        }
        (None, None) => {
            return Err("symbols needs a path, or a symbol name to search the workspace".into());
        }
    };
    Ok(format::symbols(
        &mut Sources::new(ctx.files, ctx.root),
        &listed(&found),
        SYMBOLS,
    ))
}

fn diagnostics(ctx: &ToolCtx, server: &mut Server, wanted: &Wanted) -> Result<String, String> {
    let path = wanted.path.ok_or("diagnostics needs the path of a file")?;
    let uri = server.sync(ctx, path)?;
    let found = server.diagnostics(ctx, &uri, server.entry.timeout_ms)?;
    let mut sources = Sources::new(ctx.files, ctx.root);
    let shown = inside(ctx.root, path).unwrap_or(path);
    let none = || format!("no errors or warnings reported for {shown}");
    Ok(format::problems(&mut sources, &uri, &found, WARNINGS, PROBLEMS).unwrap_or_else(none))
}

fn act(
    ctx: &ToolCtx,
    server: &mut Server,
    action: &str,
    wanted: &Wanted,
) -> Result<String, String> {
    let (method, cap) = match action {
        "symbols" => return symbols(ctx, server, wanted),
        "diagnostics" => return diagnostics(ctx, server, wanted),
        "definition" => ("textDocument/definition", DEFINITIONS),
        "references" => ("textDocument/references", REFERENCES),
        "hover" => ("textDocument/hover", 0),
        other => {
            return Err(format!(
                "{other} is not an action; use one of {}",
                ACTIONS.join(", ")
            ));
        }
    };
    let target = resolve(ctx, server, wanted)?;
    let mut params = at(&target);
    if action == "references" {
        let context = Value::Object(vec![("includeDeclaration".into(), Value::Bool(false))]);
        params.push(("context".into(), context));
    }
    let answer = server.ask(ctx, method, Value::Object(params))?;
    if action == "hover" {
        return Ok(format::hover(&answer));
    }
    Ok(format::locations(
        &mut Sources::new(ctx.files, ctx.root),
        &listed(&answer),
        cap,
    ))
}

fn given<'a>(input: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    match input.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => args::filled(input, key).map(Some),
    }
}

impl Tool for CodeNav {
    fn name(&self) -> &'static str {
        "LSP"
    }

    fn description(&self) -> &'static str {
        "Ask the language server about code instead of searching its text: where a symbol is defined (definition), every place that uses it (references), the symbols of a file or of the workspace (symbols), its type and documentation (hover), or the compile errors and warnings of a file (diagnostics). Point at code with a path and a 1-based line (and column, or the symbol on that line), or with a symbol name, inside the file at path or anywhere in the workspace. Answers are path:line:col with the source line."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("action", Schema::Choice(&ACTIONS), "What to ask"),
            optional("path", Schema::String, "File, relative to the project root"),
            optional("line", Schema::Integer, "Line, starting at 1"),
            optional("column", Schema::Integer, "Column, starting at 1"),
            optional(
                "symbol",
                Schema::String,
                "Symbol name, such as a class, method or function",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "path")
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let action = args::filled(input, "action")?;
        let path = given(input, "path")?.map(|path| args::resolve(ctx.root, path));
        let wanted = Wanted {
            path: path.as_deref(),
            line: args::count(input, "line")?,
            column: args::count(input, "column")?,
            symbol: given(input, "symbol")?,
        };
        self.servers
            .on(ctx, wanted.path, |server| act(ctx, server, action, &wanted))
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

    #[test]
    fn definition_from_a_line_and_the_symbol_on_it_points_at_the_declaration() {
        let machine = machine();
        machine.wire.answers(
            "textDocument/definition",
            r#"[{"uri":"file:///work/src/Shop.java","range":{"start":{"line":4,"character":8},"end":{}}}]"#,
        );
        let out = nav(vec![entry("java", ".java")])
            .run(
                &machine.ctx(),
                &args(
                    r#"{"action":"definition","path":"src/Shop.java","line":3,"symbol":"total"}"#,
                ),
            )
            .unwrap();
        assert_eq!(out, "src/Shop.java:5:9  int total() { return 1; }");
        assert!(
            asked(&machine, "textDocument/definition")
                .contains(r#""position":{"line":2,"character":8}"#)
        );
        assert!(asked(&machine, "textDocument/didOpen").contains(r#""languageId":"java""#));
    }

    #[test]
    fn references_of_a_workspace_symbol_leave_out_the_declaration_and_are_capped() {
        let machine = machine();
        machine.wire.answers(
            "workspace/symbol",
            r#"[{"name":"totals","kind":12,"location":{"uri":"file:///work/src/Shop.java","range":{"start":{"line":0,"character":0}}}},
                {"name":"total()","kind":6,"location":{"uri":"file:///work/src/Shop.java","range":{"start":{"line":4,"character":4}}}}]"#,
        );
        let one =
            r#"{"uri":"file:///work/src/Shop.java","range":{"start":{"line":2,"character":8}}}"#;
        let many = format!("[{}]", vec![one; 52].join(","));
        machine.wire.answers("textDocument/references", &many);
        let out = nav(vec![entry("java", ".java")])
            .run(
                &machine.ctx(),
                &args(r#"{"action":"references","symbol":"total"}"#),
            )
            .unwrap();
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[0], "src/Shop.java:3:9  total();");
        assert_eq!(lines.len(), 51);
        assert!(lines[50].starts_with("... 2 more;"));
        let request = asked(&machine, "textDocument/references");
        assert!(
            request.contains(r#""position":{"line":4,"character":8}"#),
            "{request}"
        );
        assert!(request.contains(r#""includeDeclaration":false"#));
    }

    #[test]
    fn symbols_hover_and_diagnostics_of_a_file_are_compact() {
        let machine = machine();
        machine.wire.answers(
            "textDocument/documentSymbol",
            r#"[{"name":"Shop","kind":5,"selectionRange":{"start":{"line":0,"character":6}},"children":[{"name":"pay()","kind":6,"selectionRange":{"start":{"line":1,"character":9}}}]}]"#,
        );
        machine.wire.answers(
            "textDocument/hover",
            r#"{"contents":{"kind":"plaintext","value":"void Shop.pay()"}}"#,
        );
        machine.wire.answers(
            "textDocument/didOpen",
            r#"{"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":"file:///work/src/Shop.java","diagnostics":[{"range":{"start":{"line":2,"character":8}},"severity":2,"message":"unused result"}]}}"#,
        );
        let tool = nav(vec![entry("java", ".java")]);
        let ctx = machine.ctx();
        let run = |input: &str| tool.run(&ctx, &args(input)).unwrap();
        assert_eq!(
            run(r#"{"action":"symbols","path":"src/Shop.java"}"#),
            "1 class Shop\n  2 method pay()"
        );
        assert_eq!(
            run(r#"{"action":"hover","path":"src/Shop.java","symbol":"pay"}"#),
            "void Shop.pay()"
        );
        assert!(
            asked(&machine, "textDocument/hover")
                .contains(r#""position":{"line":1,"character":9}"#)
        );
        assert_eq!(
            run(r#"{"action":"diagnostics","path":"src/Shop.java"}"#),
            "src/Shop.java:3:9 warning: unused result"
        );
        assert_eq!(machine.opened.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_file_no_server_serves_or_a_vague_question_says_what_to_give() {
        let machine = machine();
        let tool = nav(vec![entry("java", ".java"), entry("python", ".py")]);
        let ctx = machine.ctx();
        let error = tool
            .run(
                &ctx,
                &args(r#"{"action":"definition","path":"a.go","line":1}"#),
            )
            .unwrap_err();
        assert!(
            error.contains(
                "no language server is configured for a.go; LSP serves java (.java), python (.py)"
            ),
            "{error}"
        );
        let error = tool
            .run(&ctx, &args(r#"{"action":"references","symbol":"pay"}"#))
            .unwrap_err();
        assert!(error.contains("pass a path"));
        let error = tool
            .run(
                &ctx,
                &args(r#"{"action":"definition","path":"src/Shop.java"}"#),
            )
            .unwrap_err();
        assert!(error.contains("give a path with a line"));
        let error = tool
            .run(
                &ctx,
                &args(r#"{"action":"hover","path":"src/Shop.java","line":9}"#),
            )
            .unwrap_err();
        assert!(error.contains("line 9 is outside the file; it has 6 lines"));
    }

    #[test]
    fn a_server_that_stopped_is_started_again_on_the_next_call() {
        let machine = machine();
        machine.wire.ends();
        let tool = nav(vec![entry("java", ".java")]);
        let input = args(r#"{"action":"symbols","path":"src/Shop.java"}"#);
        assert!(tool.run(&machine.ctx(), &input).is_err());
        assert!(tool.run(&machine.ctx(), &input).is_err());
        assert_eq!(machine.opened.lock().unwrap().len(), 2);
    }

    #[test]
    fn the_tool_only_reads_declares_its_path_and_exists_only_when_configured() {
        let tool = nav(vec![entry("java", ".java")]);
        assert!(tool.read_only());
        assert_eq!(
            tool.paths(&args(r#"{"action":"symbols","path":"../x.java"}"#)),
            vec!["../x.java"]
        );
        assert!(crate::tools::lsp::tools(&Servers::default(), false).is_empty());
        assert_eq!(
            crate::tools::lsp::tools(&tool.servers, false)[0].name(),
            "LSP"
        );
        let bundled = crate::tools::lsp::tools(&Servers::default(), true);
        assert_eq!(bundled[0].name(), "LSP");
    }
}
