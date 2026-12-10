use super::config::Entry;
use super::rpc::{Failure, Rpc};
use super::uri::from_path;
use json::Value;
use sdk::ToolCtx;
use std::collections::BTreeMap;

const LANGUAGE_IDS: [(&str, &str); 6] = [
    (".tsx", "typescriptreact"),
    (".jsx", "javascriptreact"),
    (".ts", "typescript"),
    (".js", "javascript"),
    (".py", "python"),
    (".java", "java"),
];

const WORKSPACE: &str = "{workspace_id}";

fn workspace_id(root: &str) -> String {
    let digest = encoding::sha256::sha256_hex(root.as_bytes());
    digest.chars().take(16).collect()
}

struct Document {
    version: u64,
    text: String,
}

pub struct Server {
    pub entry: Entry,
    rpc: Rpc,
    documents: BTreeMap<String, Document>,
    published: BTreeMap<String, Vec<Value>>,
    pub broken: bool,
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn initialize(root: &str) -> Result<Value, String> {
    let uri = text(&from_path(root)).to_json();
    let path = text(root).to_json();
    json::parse(&format!(
        r#"{{"processId":null,"rootUri":{uri},"rootPath":{path},
        "workspaceFolders":[{{"uri":{uri},"name":"workspace"}}],
        "capabilities":{{"workspace":{{"symbol":{{}},"workspaceFolders":true,"configuration":true}},
        "textDocument":{{"synchronization":{{}},"definition":{{"linkSupport":true}},"references":{{}},
        "documentSymbol":{{"hierarchicalDocumentSymbolSupport":true}},
        "hover":{{"contentFormat":["plaintext","markdown"]}},
        "publishDiagnostics":{{"versionSupport":true}}}}}}}}"#
    ))
}

fn opened(uri: &str, language: &str, content: &str) -> Value {
    let item = object(vec![
        ("uri", text(uri)),
        ("languageId", text(language)),
        ("version", Value::Number(1.0)),
        ("text", text(content)),
    ]);
    object(vec![("textDocument", item)])
}

fn changed(uri: &str, version: u64, content: &str) -> Value {
    let identifier = object(vec![
        ("uri", text(uri)),
        ("version", Value::Number(version as f64)),
    ]);
    let change = Value::Array(vec![object(vec![("text", text(content))])]);
    object(vec![
        ("textDocument", identifier),
        ("contentChanges", change),
    ])
}

fn language_id<'a>(entry: &'a Entry, path: &str) -> &'a str {
    let known = LANGUAGE_IDS.iter().find(|(end, _)| path.ends_with(end));
    known.map_or(entry.language.as_str(), |(_, id)| id)
}

impl Server {
    pub fn start(ctx: &ToolCtx, entry: &Entry) -> Result<Server, String> {
        let command = entry.command.replace(WORKSPACE, &workspace_id(ctx.root));
        let process = ctx.shell.open(&command, ctx.root).map_err(|error| {
            format!(
                "could not start the {} language server: {error}",
                entry.language
            )
        })?;
        let mut server = Server {
            entry: entry.clone(),
            rpc: Rpc::new(process),
            documents: BTreeMap::new(),
            published: BTreeMap::new(),
            broken: false,
        };
        server.ask(ctx, "initialize", initialize(ctx.root)?)?;
        server.notify("initialized", object(Vec::new()))?;
        Ok(server)
    }

    fn explain(&mut self, method: &str, failure: Failure) -> String {
        let (language, ms) = (&self.entry.language, self.entry.timeout_ms);
        match failure {
            Failure::Silent => format!(
                "the {language} language server did not answer {method} within {ms} ms; it may still be indexing the project, so try again in a moment, or raise lsp.{language}.timeout_ms in the settings"
            ),
            Failure::Refused(said) => said,
            Failure::Broken(said) => {
                self.broken = true;
                format!(
                    "the {language} language server stopped ({said}); check that `{}` is installed and runs from the workspace, or fix lsp.{language} in the settings",
                    self.entry.program
                )
            }
        }
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<(), String> {
        let sent = self.rpc.notify(method, params);
        sent.map_err(|said| self.explain(method, Failure::Broken(said)))
    }

    fn keep(
        published: &mut BTreeMap<String, Vec<Value>>,
        documents: &BTreeMap<String, Document>,
        incoming: &Value,
    ) {
        if incoming.get("method").and_then(Value::as_str) != Some("textDocument/publishDiagnostics")
        {
            return;
        }
        let Some(params) = incoming.get("params") else {
            return;
        };
        let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
        let version = params.get("version").and_then(Value::as_f64);
        let current = documents.get(uri).map(|document| document.version as f64);
        if version.is_some() && version != current {
            return;
        }
        let found = params
            .get("diagnostics")
            .and_then(Value::as_array)
            .unwrap_or_default();
        published.insert(uri.to_string(), found.to_vec());
    }

    pub fn ask(&mut self, ctx: &ToolCtx, method: &str, params: Value) -> Result<Value, String> {
        let (published, documents) = (&mut self.published, &self.documents);
        let answer = self.rpc.request(
            ctx.clock,
            self.entry.timeout_ms,
            (method, params),
            &mut |incoming| Server::keep(published, documents, incoming),
        );
        answer.map_err(|failure| self.explain(method, failure))
    }

    pub fn sync(&mut self, ctx: &ToolCtx, path: &str) -> Result<String, String> {
        let text = ctx.files.read(path)?;
        let uri = from_path(path);
        let known = self.documents.get(&uri);
        let version = match known.map(|document| (document.version, document.text == text)) {
            Some((_, true)) => return Ok(uri),
            Some((version, false)) => {
                self.notify("textDocument/didChange", changed(&uri, version + 1, &text))?;
                version + 1
            }
            None => {
                let id = language_id(&self.entry, path);
                self.notify("textDocument/didOpen", opened(&uri, id, &text))?;
                1
            }
        };
        self.published.remove(&uri);
        self.documents
            .insert(uri.clone(), Document { version, text });
        Ok(uri)
    }

    pub fn diagnostics(
        &mut self,
        ctx: &ToolCtx,
        uri: &str,
        wait_ms: u64,
    ) -> Result<Vec<Value>, String> {
        if let Some(found) = self.published.get(uri) {
            return Ok(found.clone());
        }
        let (published, documents) = (&mut self.published, &self.documents);
        let heard = self.rpc.until(ctx.clock, wait_ms, &mut |incoming| {
            Server::keep(published, documents, incoming);
            published.contains_key(uri)
        });
        heard.map_err(|said| {
            self.explain("textDocument/publishDiagnostics", Failure::Broken(said))
        })?;
        Ok(self.published.get(uri).cloned().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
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
}
