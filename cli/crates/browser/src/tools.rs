use std::sync::OnceLock;

use json::Value;
use json::schema::Schema;
use sdk::front::Front;
use sdk::{Image, Output, Tool, ToolCtx};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crate::batch;
use crate::host;
use crate::relayed::{self, Elsewhere};
use crate::session::{Ask, CONNECT_WAIT, Session};
use crate::spec;
use crate::value::{is_true, list, text, texts};

const READ_ONLY: [&str; 8] = [
    "find",
    "get_page_text",
    "list_connected_browsers",
    "read_console_messages",
    "read_network_requests",
    "read_page",
    "shortcuts_list",
    "tabs_context_mcp",
];

pub struct BrowserTool {
    declared: &'static Value,
    ask: Option<Ask>,
    far: Option<Arc<dyn Elsewhere>>,
}

const CANCEL_POLL: Duration = Duration::from_millis(100);

fn watch(front: &dyn Front, cancel: &AtomicBool, done: &AtomicBool) {
    while !done.load(Ordering::SeqCst) {
        cancel.fetch_or(front.cancelled(), Ordering::SeqCst);
        thread::sleep(CANCEL_POLL);
    }
}

pub fn tools(ask: Option<Ask>) -> Vec<Box<dyn Tool>> {
    made(ask, None)
}

pub fn tools_reaching(far: &Arc<dyn Elsewhere>) -> Vec<Box<dyn Tool>> {
    made(None, Some(far))
}

fn made(ask: Option<Ask>, far: Option<&Arc<dyn Elsewhere>>) -> Vec<Box<dyn Tool>> {
    spec::tools()
        .iter()
        .map(|declared| {
            Box::new(BrowserTool {
                declared,
                ask: ask.clone(),
                far: far.cloned(),
            }) as Box<dyn Tool>
        })
        .collect()
}

pub fn session_key() -> &'static str {
    static KEY: OnceLock<String> = OnceLock::new();
    KEY.get_or_init(|| format!("{}-{}", sys::brand::name(), std::process::id()))
}

pub fn read_only(name: &str, input: &Value) -> bool {
    match name {
        "computer" => matches!(text(input, "action"), "screenshot" | "zoom"),
        "tabs_context_mcp" => !is_true(input, "createIfEmpty"),
        "browser_batch" => batch::read_only(input, |item, item_input| {
            item != "browser_batch" && read_only(item, item_input)
        }),
        _ => READ_ONLY.contains(&name),
    }
}

pub fn uploads(name: &str, input: &Value) -> Vec<String> {
    let listed = |input: &Value| -> Vec<String> {
        let paths = list(input, "paths").iter().filter_map(Value::as_str);
        paths.map(str::to_string).collect()
    };
    match name {
        "file_upload" => listed(input),
        "browser_batch" => list(input, "actions")
            .iter()
            .filter(|action| text(action, "name") == "file_upload")
            .flat_map(|action| action.get("input").map(listed).unwrap_or_default())
            .collect(),
        _ => Vec::new(),
    }
}

impl BrowserTool {
    fn relayed(&self, ctx: &ToolCtx, args: &Value) -> Option<Result<Value, String>> {
        let far = self.far.as_ref().filter(|far| far.takes())?;
        let cancelled = || ctx.front.cancelled();
        let call = (self.name(), args);
        sent(far.as_ref(), Path::new(ctx.root), call, &cancelled)
    }

    fn elsewhere(&self, ctx: &ToolCtx, args: &Value, problem: String) -> Result<Output, String> {
        let far = relayed::fallback().ok_or(problem)?;
        let cancelled = || ctx.front.cancelled();
        let call = (self.name(), args);
        let answer = sent(far.as_ref(), Path::new(ctx.root), call, &cancelled);
        output(&answer.ok_or("no browser is available here")??)
    }
}

fn sent(
    far: &dyn Elsewhere,
    root: &Path,
    (name, args): (&str, &Value),
    cancelled: &dyn Fn() -> bool,
) -> Option<Result<Value, String>> {
    let input = match relayed::prepared(root, name, args) {
        Ok(input) => input,
        Err(problem) => return Some(Err(problem)),
    };
    let answered = far.call(name, &input, cancelled)?;
    Some(answered.map(|answer| relayed::settled(root, (name, args), answer)))
}

pub fn output(answer: &Value) -> Result<Output, String> {
    let body = texts(answer);
    if is_true(answer, "isError") {
        return Err(body);
    }
    let images = list(answer, "content")
        .iter()
        .filter(|part| text(part, "type") == "image")
        .map(|part| Image {
            media_type: match text(part, "mimeType") {
                "" => "image/jpeg".to_string(),
                given => given.to_string(),
            },
            data: text(part, "data").to_string(),
        })
        .collect();
    Ok(Output { text: body, images })
}

impl Tool for BrowserTool {
    fn name(&self) -> &'static str {
        text(self.declared, "name")
    }

    fn description(&self) -> &'static str {
        text(self.declared, "description")
    }

    fn schema(&self) -> Schema {
        spec::schema(self.declared)
    }

    fn read_only(&self) -> bool {
        READ_ONLY.contains(&self.name())
    }

    fn read_only_for(&self, args: &Value) -> bool {
        read_only(self.name(), args)
    }

    fn edits(&self) -> bool {
        false
    }

    fn paths(&self, args: &Value) -> Vec<String> {
        uploads(self.name(), args)
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        self.run_output(ctx, args).map(|output| output.text)
    }

    fn run_output(&self, ctx: &ToolCtx, args: &Value) -> Result<Output, String> {
        if let Some(answer) = self.relayed(ctx, args) {
            return output(&answer?);
        }
        if !crate::home::here().is_ok_and(|home| home.enabled()) {
            let off = "The browser is off here: the person turns it on with /browser.";
            return self.elsewhere(ctx, args, off.to_string());
        }
        let link = match host::link() {
            Ok(link) => link,
            Err(problem) => return self.elsewhere(ctx, args, problem),
        };
        let (cancel, done) = (AtomicBool::new(false), AtomicBool::new(false));
        let answer = thread::scope(|scope| {
            scope.spawn(|| watch(ctx.front, &cancel, &done));
            let session = Session {
                key: session_key(),
                link,
                root: Path::new(ctx.root),
                ask: self.ask.as_ref(),
                cancel: &cancel,
                connect_wait: CONNECT_WAIT,
                relayed: false,
            };
            let answer = session.call(self.name(), args);
            done.store(true, Ordering::SeqCst);
            answer
        });
        output(&answer)
    }
}

#[cfg(test)]
mod tests;
