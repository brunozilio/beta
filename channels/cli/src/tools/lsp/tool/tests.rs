use super::*;
use crate::tools::lsp::config::Entry;
use crate::tools::lsp::testing::{Machine, entry};
use testkit::args;

const SOURCE: &str =
    "class Shop {\n    void pay() {\n        total();\n    }\n    int total() { return 1; }\n}\n";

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
    let one = r#"{"uri":"file:///work/src/Shop.java","range":{"start":{"line":2,"character":8}}}"#;
    let many = format!("[{}]", vec![one; 52].join(","));
    machine.wire.answers("textDocument/references", &many);
    let out = nav(vec![entry("java", ".java")])
        .run(&machine.ctx(), &call("findReferences", 5, 9))
        .unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "src/Shop.java:3:9  total();");
    assert_eq!(lines.len(), 51);
    assert!(asked(&machine, "textDocument/references").contains(r#""includeDeclaration":true"#));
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
        asked(&machine, "textDocument/hover").contains(r#""position":{"line":1,"character":9}"#)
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
    assert!(asked(&machine, "callHierarchy/incomingCalls").contains(r#""item":{"name":"total()""#));
}

#[test]
fn a_file_no_server_serves_or_a_line_outside_the_file_says_what_to_give() {
    let machine = machine();
    let tool = nav(vec![entry("java", ".java"), entry("python", ".py")]);
    let ctx = machine.ctx();
    let go = args(r#"{"operation":"goToDefinition","filePath":"a.go","line":1,"character":1}"#);
    let error = tool.run(&ctx, &go).unwrap_err();
    assert!(
        error.contains(
            "no language server is configured for /work/a.go; LSP serves java (.java), python (.py)"
        ) || error.contains(
            "no language server is configured for a.go; LSP serves java (.java), python (.py)"
        ),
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
