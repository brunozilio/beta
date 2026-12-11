use super::files::absolute;
use crate::tools::lsp::Servers;
use json::Value;
use sdk::{Past, Reminder, ToolCtx};

const EDITS: [&str; 2] = ["edit_file", "write_file"];

pub struct Diagnostics {
    pub servers: Servers,
}

impl Reminder for Diagnostics {
    fn name(&self) -> &'static str {
        "diagnostics"
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, _main: bool) -> Option<String> {
        if !past.ok || !EDITS.contains(&past.tool.as_str()) {
            return None;
        }
        let args = json::parse(&past.args).ok()?;
        let path = args.get("path").and_then(Value::as_str)?;
        self.servers.errors(ctx, &absolute(ctx.root, path))
    }
}

#[cfg(test)]
mod tests {
    use super::Diagnostics;
    use crate::hooks::reminders::testing::past;
    use crate::tools::lsp::testing::Machine;
    use crate::tools::lsp::{Servers, load};
    use sdk::Reminder;

    const CONFIG: &str =
        r#"{"lsp":{"java":{"command":"jdtls","extensions":[".java"],"timeout_ms":1000}}}"#;
    const BROKEN: &str = r#"{"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":"file:///work/A.java","diagnostics":[
        {"range":{"start":{"line":0,"character":10}},"severity":1,"message":"';' expected"},
        {"range":{"start":{"line":0,"character":0}},"severity":2,"message":"unused"}]}}"#;

    fn servers() -> Servers {
        Servers::new(load(&json::parse(CONFIG).unwrap()).unwrap())
    }

    #[test]
    fn an_edit_to_a_file_a_running_server_serves_brings_back_its_errors_only() {
        let machine = Machine::default();
        machine.wire.answers("initialize", "{}");
        let servers = servers();
        let reminder = Diagnostics {
            servers: servers.clone(),
        };
        machine.file("/work/A.java", "class A {}");
        let ctx = machine.ctx();
        servers
            .on(&ctx, Some("/work/A.java"), |server| {
                server.sync(&ctx, "/work/A.java")
            })
            .unwrap();
        machine.file("/work/A.java", "class A { int x }");
        machine.wire.answers("textDocument/didChange", BROKEN);
        let said = reminder.after(
            &ctx,
            &past("edit_file", r#"{"path":"A.java"}"#, true),
            false,
        );
        assert_eq!(
            said.as_deref(),
            Some(
                "The java language server reports errors in this file after the change; fix them now:\nA.java:1:11 error: ';' expected"
            )
        );
    }

    #[test]
    fn nothing_is_said_without_a_running_server_or_after_other_calls() {
        let machine = Machine::default();
        let reminder = Diagnostics { servers: servers() };
        machine.file("/work/A.java", "class A {}");
        let ctx = machine.ctx();
        assert_eq!(
            reminder.after(
                &ctx,
                &past("write_file", r#"{"path":"A.java"}"#, true),
                true
            ),
            None
        );
        assert_eq!(
            reminder.after(
                &ctx,
                &past("edit_file", r#"{"path":"A.java"}"#, false),
                true
            ),
            None
        );
        assert_eq!(
            reminder.after(&ctx, &past("read_file", r#"{"path":"A.java"}"#, true), true),
            None
        );
        assert!(machine.opened.lock().unwrap().is_empty());
        assert!(crate::hooks::reminders::diagnostics(&Servers::default(), false).is_none());
        assert!(crate::hooks::reminders::diagnostics(&Servers::default(), true).is_some());
    }
}
