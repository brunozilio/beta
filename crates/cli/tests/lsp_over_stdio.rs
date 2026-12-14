#[cfg(test)]
mod tests {
    use builtin::hooks::reminders;
    use builtin::tools::lsp;
    use sdk::{Past, ToolCtx};
    use std::path::{Path, PathBuf};
    use testkit::{Screen, Shelf};

    const SERVER: &str = r#"cr=$(printf '\r')
reply() { printf 'Content-Length: %s\r\n\r\n%s' "${#1}" "$1"; }
length=0
while IFS= read -r line; do
  line=${line%"$cr"}
  case $line in
    Content-Length:*) length=${line#Content-Length: } ;;
    '')
      body=$(dd bs=1 count="$length" 2>/dev/null)
      id=$(printf '%s' "$body" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
      case $body in
        *'"method":"initialize"'*)
          reply '{"jsonrpc":"2.0","id":"s1","method":"workspace/configuration","params":{"items":[{}]}}'
          reply "{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":{\"capabilities\":{}}}" ;;
        *'"method":"textDocument/definition"'*)
          reply "{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":[{\"uri\":\"file://$ROOT/src/Shop.java\",\"range\":{\"start\":{\"line\":4,\"character\":8},\"end\":{\"line\":4,\"character\":13}}}]}" ;;
        *'"method":"textDocument/didChange"'*)
          reply "{\"jsonrpc\":\"2.0\",\"method\":\"textDocument/publishDiagnostics\",\"params\":{\"uri\":\"file://$ROOT/src/Shop.java\",\"diagnostics\":[{\"range\":{\"start\":{\"line\":4,\"character\":26}},\"severity\":1,\"message\":\"';' expected\"}]}}" ;;
        *'"method":"shutdown"'*)
          touch "$ROOT/shut"
          reply "{\"jsonrpc\":\"2.0\",\"id\":$id,\"result\":null}" ;;
      esac ;;
  esac
done
"#;

    const SOURCE: &str = "class Shop {\n    void pay() {\n        total();\n    }\n    int total() { return 1; }\n}\n";

    fn folder() -> PathBuf {
        let name = format!("beta-lsp-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("src")).unwrap();
        path
    }

    fn configured(root: &Path) -> json::Value {
        let script = root.join("server.sh");
        let body = format!("ROOT='{}'\n{SERVER}", root.display());
        std::fs::write(&script, body).unwrap();
        std::fs::write(root.join("src/Shop.java"), SOURCE).unwrap();
        let entry = format!(
            r#"{{"lsp":{{"java":{{"command":"sh","args":["{}"],"extensions":[".java"],"timeout_ms":10000}}}}}}"#,
            script.display()
        );
        json::parse(&entry).unwrap()
    }

    #[test]
    fn a_language_server_answers_over_stdio_and_reports_errors_after_an_edit() {
        let folder = folder();
        let config = configured(&folder);
        let root = folder.to_string_lossy().into_owned();
        let path = std::env::var("PATH").unwrap_or_default();
        let machine = local::Machine::new(vec![("PATH".to_string(), path)]);
        let screen = Screen::default();
        let ctx = ToolCtx {
            root: &root,
            agent: "main",
            files: &machine.files,
            shell: &machine.shell,
            front: &screen,
            http: &machine.http,
            clock: &machine.clock,
            random: &machine.random,
            vault: &Shelf::default(),
            core: None,
        };
        let servers = lsp::Servers::new(lsp::load(&config).unwrap());
        let tools = lsp::tools(&servers, false);
        let asked = json::parse(
            r#"{"operation":"goToDefinition","filePath":"src/Shop.java","line":3,"character":9}"#,
        )
        .unwrap();
        let found = tools[0].run(&ctx, &asked).unwrap();
        assert_eq!(found, "src/Shop.java:5:9  int total() { return 1; }");
        let broken = SOURCE.replace("return 1;", "return 1");
        std::fs::write(folder.join("src/Shop.java"), broken).unwrap();
        let edited = Past {
            tool: "Edit".to_string(),
            args: r#"{"file_path":"src/Shop.java"}"#.to_string(),
            ok: true,
        };
        assert!(reminders::diagnostics(&servers, false).is_some());
        let reminder = reminders::Diagnostics {
            servers: servers.clone(),
        };
        let said = reminder.after(&ctx, &edited, true).unwrap();
        assert!(
            said.ends_with("src/Shop.java:5:27 error: ';' expected"),
            "{said}"
        );
        drop((reminder, tools, servers));
        assert!(folder.join("shut").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
