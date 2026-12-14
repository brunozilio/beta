use super::*;
use crate::tools::lsp::testing::Machine;

fn entry() -> Entry {
    Entry {
        language: "java".into(),
        program: "jdtls".into(),
        command: "'jdtls'".into(),
        extensions: vec![".java".into()],
        timeout_ms: 1000,
    }
}

fn started(machine: &Machine) -> Server {
    machine.wire.answers("initialize", r#"{"capabilities":{}}"#);
    Server::start(&machine.ctx(), &entry()).unwrap()
}

#[test]
fn a_server_starts_in_the_workspace_and_says_initialized_after_its_answer() {
    let machine = Machine::default();
    started(&machine);
    assert_eq!(
        machine.opened.lock().unwrap()[0],
        ("'jdtls'".to_string(), "/work".to_string())
    );
    assert_eq!(machine.wire.methods()[..2], ["initialize", "initialized"]);
    assert!(machine.wire.sent()[0].contains(r#""rootUri":"file:///work""#));
}

#[test]
fn the_workspace_placeholder_becomes_a_stable_id_of_the_workspace_folder() {
    let machine = Machine::default();
    machine.wire.answers("initialize", "{}");
    let mut placed = entry();
    placed.command = "'java' '-data' '/home/lsp/jdtls/data/{workspace_id}'".into();
    Server::start(&machine.ctx(), &placed).unwrap();
    let id = workspace_id("/work");
    assert_eq!(id.len(), 16);
    assert_ne!(id, workspace_id("/other"));
    assert_eq!(
        machine.opened.lock().unwrap()[0].0,
        format!("'java' '-data' '/home/lsp/jdtls/data/{id}'")
    );
}

#[test]
fn a_file_is_opened_once_and_changed_only_when_its_text_changed() {
    let machine = Machine::default();
    let mut server = started(&machine);
    machine.file("/work/A.java", "class A {}");
    let ctx = machine.ctx();
    assert_eq!(
        server.sync(&ctx, "/work/A.java").unwrap(),
        "file:///work/A.java"
    );
    server.sync(&ctx, "/work/A.java").unwrap();
    machine.file("/work/A.java", "class A { }");
    server.sync(&ctx, "/work/A.java").unwrap();
    let methods = machine.wire.methods();
    assert_eq!(
        methods[2..],
        ["textDocument/didOpen", "textDocument/didChange"]
    );
    let sent = machine.wire.sent();
    assert!(sent[2].contains(r#""languageId":"java","version":1"#));
    assert!(sent[3].contains(r#""version":2},"contentChanges":[{"text":"class A { }"}]"#));
}

#[test]
fn diagnostics_wait_for_the_current_version_and_ignore_older_ones() {
    let machine = Machine::default();
    let mut server = started(&machine);
    machine.file("/work/A.java", "class A {}");
    let ctx = machine.ctx();
    let uri = server.sync(&ctx, "/work/A.java").unwrap();
    machine.wire.says(r#"{"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":"file:///work/A.java","version":0,"diagnostics":[{"message":"old"}]}}"#);
    machine.wire.says(r#"{"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":"file:///work/A.java","version":1,"diagnostics":[{"message":"new"}]}}"#);
    let found = server.diagnostics(&ctx, &uri, 1000).unwrap();
    assert_eq!(found[0].get("message").and_then(Value::as_str), Some("new"));
    assert!(
        server
            .diagnostics(&ctx, "file:///work/B.java", 1000)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_missing_or_slow_server_says_what_to_do() {
    let machine = Machine::default();
    let error = Server::start(&machine.ctx(), &entry()).err().unwrap();
    assert!(
        error.contains("did not answer initialize within 1000 ms"),
        "{error}"
    );
    assert!(error.contains("lsp.java.timeout_ms"));
    machine.wire.ends();
    let error = Server::start(&machine.ctx(), &entry()).err().unwrap();
    assert!(
        error.contains("stopped (the process ended with status 127)"),
        "{error}"
    );
    assert!(error.contains("check that `jdtls` is installed"));
}
