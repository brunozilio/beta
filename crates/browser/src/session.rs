use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use json::Value;

use crate::host::Link;
use crate::hub::{BrowserInfo, Resolved, no_browser};
use crate::value::{is_true, object, string, take, text, text_result};
use crate::{batch, files, find, spec};

pub type Ask = Arc<dyn Fn(&str, &str) -> Option<String> + Send + Sync>;

pub const CALL_WAIT: Duration = Duration::from_secs(150);
pub const CONNECT_WAIT: Duration = Duration::from_secs(5);
const CONNECT_POLL: Duration = Duration::from_millis(250);
const PAIRING_WAIT: Duration = Duration::from_secs(120);

pub struct Session<'a> {
    pub key: &'a str,
    pub link: Link,
    pub root: &'a Path,
    pub ask: Option<&'a Ask>,
    pub cancel: &'a AtomicBool,
    pub connect_wait: Duration,
}

impl Session<'_> {
    pub fn call(&self, name: &str, input: &Value) -> Value {
        if !spec::known(name) {
            return text_result(format!("Unknown browser tool \"{name}\"."), true);
        }
        match name {
            "browser_batch" => batch::run(self, input),
            _ => self.dispatch(name, input, true),
        }
    }

    pub fn dispatch(&self, name: &str, input: &Value, standalone: bool) -> Value {
        let answer = match name {
            "list_connected_browsers" => self.listed(),
            "select_browser" => self.select(input),
            "switch_browser" => self.switch(),
            _ => self
                .device()
                .and_then(|device| self.forward(&device, name, input, standalone)),
        };
        answer.unwrap_or_else(|message| text_result(message, true))
    }

    pub(crate) fn device(&self) -> Result<String, String> {
        let deadline = Instant::now() + self.connect_wait;
        let mut resolved = self.link.resolve(self.key, self.cancel)?;
        while resolved == Resolved::NoneConnected
            && Instant::now() < deadline
            && !self.cancel.load(Ordering::SeqCst)
        {
            thread::sleep(CONNECT_POLL);
            resolved = self.link.resolve(self.key, self.cancel)?;
        }
        match resolved {
            Resolved::Browser(device) => Ok(device),
            Resolved::NoneConnected => Err(no_browser()),
            Resolved::Several(browsers) => Err(several(&browsers)),
        }
    }

    fn forward(
        &self,
        device: &str,
        name: &str,
        input: &Value,
        standalone: bool,
    ) -> Result<Value, String> {
        let input = match name {
            "file_upload" => files::attach(input, self.root, files::UPLOAD_LIMIT)?,
            _ => input.clone(),
        };
        let answer = self.ask(device, name, &input, standalone)?;
        Ok(match name {
            "find" if is_true(&answer, "isError") => answer,
            "find" => find::answer(text(&input, "query"), &answer, self.ask),
            "computer" if is_true(&input, "save_to_disk") => files::save_images(answer, self.root),
            _ => well_formed(answer),
        })
    }

    pub fn ask(
        &self,
        device: &str,
        tool: &str,
        input: &Value,
        standalone: bool,
    ) -> Result<Value, String> {
        self.sent(device, (tool, input), standalone, CALL_WAIT)
    }

    pub(crate) fn ask_within(
        &self,
        device: &str,
        tool: &str,
        input: &Value,
        wait: Duration,
    ) -> Result<Value, String> {
        self.sent(device, (tool, input), true, wait)
    }

    fn sent(
        &self,
        device: &str,
        (tool, input): (&str, &Value),
        standalone: bool,
        wait: Duration,
    ) -> Result<Value, String> {
        let message = object(vec![
            ("type", string("call")),
            ("session", string(self.key)),
            ("tool", string(tool)),
            ("input", input.clone()),
            ("standalone", Value::Bool(standalone)),
            ("sites", Value::Array(vec![string("*")])),
        ]);
        let mut answer = self.link.call(device, message, wait, self.cancel)?;
        take(&mut answer, "tabs");
        Ok(answer)
    }

    fn listed(&self) -> Result<Value, String> {
        let browsers = self.link.browsers(self.cancel)?;
        if browsers.is_empty() {
            return Ok(text_result(no_browser(), true));
        }
        let chosen = self.link.chosen(self.key, self.cancel)?;
        let only = browsers.len() == 1;
        let listed = browsers
            .iter()
            .map(|browser| {
                let in_use = chosen.as_deref() == Some(browser.device_id.as_str())
                    || (only && chosen.is_none());
                object(vec![
                    ("deviceId", string(&browser.device_id)),
                    ("name", string(&browser.name)),
                    ("platform", string(&browser.platform)),
                    ("isLocal", Value::Bool(same_os(&browser.platform))),
                    ("inUse", Value::Bool(in_use)),
                ])
            })
            .collect();
        Ok(text_result(Value::Array(listed).to_json(), false))
    }

    fn select(&self, input: &Value) -> Result<Value, String> {
        let device = text(input, "deviceId").trim();
        if device.is_empty() {
            return Ok(text_result(
                "Give the deviceId of a browser from list_connected_browsers.",
                true,
            ));
        }
        if !self.link.choose(self.key, device, self.cancel)? {
            return Ok(text_result(
                format!(
                    "No connected browser has deviceId \"{device}\". Call list_connected_browsers for the current list."
                ),
                true,
            ));
        }
        let browsers = self.link.browsers(self.cancel)?;
        let name = browsers
            .iter()
            .find(|browser| browser.device_id == device)
            .map_or("", |browser| &browser.name);
        Ok(text_result(
            format!(
                "Selected browser \"{name}\" ({device}). Browser tools in this session now act in it; call tabs_context_mcp to see its tabs."
            ),
            false,
        ))
    }

    fn switch(&self) -> Result<Value, String> {
        let browser = self.link.pair(self.key, PAIRING_WAIT, self.cancel)?;
        Ok(text_result(
            format!(
                "Connected to browser \"{}\" ({}). Browser tools in this session now act in it; call tabs_context_mcp to see its tabs.",
                browser.name, browser.device_id
            ),
            false,
        ))
    }
}

fn well_formed(answer: Value) -> Value {
    if answer.get("content").and_then(Value::as_array).is_some() {
        return answer;
    }
    let shown = answer
        .as_str()
        .map_or_else(|| answer.to_json(), str::to_string);
    text_result(shown, false)
}

fn several(browsers: &[BrowserInfo]) -> String {
    let listed: Vec<String> = browsers
        .iter()
        .map(|browser| {
            format!(
                "- {} ({}, {})",
                browser.name, browser.device_id, browser.platform
            )
        })
        .collect();
    format!(
        "Several browsers are connected and none is selected for this session:\n{}\nAsk the user which one to use with AskUserQuestion (call list_connected_browsers for the details), then call select_browser with the chosen deviceId, or switch_browser to let the user pick inside Chrome.",
        listed.join("\n")
    )
}

fn same_os(platform: &str) -> bool {
    let platform = platform.to_ascii_lowercase();
    match std::env::consts::OS {
        "macos" => platform.contains("mac"),
        "windows" => platform.contains("win"),
        "linux" => platform.contains("linux") || platform.contains("cros"),
        other => platform.contains(other),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::thread::{self, JoinHandle};

    use super::*;
    use crate::hub::Hub;
    use crate::tools::{output, read_only};
    use crate::value::{list, number, texts, whole};

    fn browser(device: &str) -> BrowserInfo {
        BrowserInfo::from_json(&object(vec![
            ("deviceId", string(device)),
            ("platform", string("mac")),
        ]))
        .unwrap()
    }

    fn fake_extension(
        hub: &Hub,
        device: &str,
        answer: fn(&Value) -> String,
    ) -> JoinHandle<Vec<Value>> {
        let (outbox, inbox) = channel::<String>();
        hub.link(browser(device), outbox);
        let answering = hub.clone();
        let device = device.to_string();
        thread::spawn(move || {
            let mut seen = Vec::new();
            for sent in inbox {
                let message = json::parse(&sent).unwrap();
                if text(&message, "type") != "call" {
                    continue;
                }
                let reply = json::parse(&answer(&message)).unwrap();
                answering.answer(&device, whole(&message, "id").unwrap(), Ok(reply));
                seen.push(message);
            }
            seen
        })
    }

    fn echo(message: &Value) -> String {
        let input = message.get("input").unwrap();
        if is_true(input, "fail") {
            return r#"{"content":[{"type":"text","text":"boom"}],"isError":true}"#.to_string();
        }
        format!(
            r#"{{"content":[{{"type":"text","text":"ran {}"}},{{"type":"image","data":"QUJD","mimeType":"image/png"}}],"isError":false,"tabs":[{{"id":1}}]}}"#,
            text(message, "tool")
        )
    }

    fn session<'a>(
        hub: &Hub,
        root: &'a Path,
        ask: Option<&'a Ask>,
        cancel: &'a AtomicBool,
    ) -> Session<'a> {
        Session {
            key: "s",
            link: Link::Local(hub.clone()),
            root,
            ask,
            cancel,
            connect_wait: Duration::ZERO,
        }
    }

    fn root(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("browser-session-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn without_a_browser_every_page_tool_says_how_to_connect_one() {
        let (hub, cancel, root) = (Hub::default(), AtomicBool::new(false), root("none"));
        let answer = session(&hub, &root, None, &cancel).call("tabs_context_mcp", &object(vec![]));
        assert_eq!(output(&answer), Err(no_browser()));
        let listed =
            session(&hub, &root, None, &cancel).call("list_connected_browsers", &object(vec![]));
        assert!(is_true(&listed, "isError"));
    }

    #[test]
    fn a_call_reaches_the_extension_and_comes_back_with_its_images() {
        let (hub, cancel, root) = (Hub::default(), AtomicBool::new(false), root("call"));
        let extension = fake_extension(&hub, "a", echo);
        let input = object(vec![
            ("tabId", number(1.0)),
            ("action", string("screenshot")),
            ("save_to_disk", Value::Bool(true)),
        ]);
        let answer = session(&hub, &root, None, &cancel).call("computer", &input);
        assert!(answer.get("tabs").is_none());
        let shown = output(&answer).unwrap();
        assert!(
            shown.text.starts_with("ran computer\nSaved to: "),
            "{}",
            shown.text
        );
        assert_eq!(
            (
                shown.images[0].media_type.as_str(),
                shown.images[0].data.as_str()
            ),
            ("image/png", "QUJD")
        );
        let listed = texts(
            &session(&hub, &root, None, &cancel).call("list_connected_browsers", &object(vec![])),
        );
        assert!(
            listed.contains(r#""deviceId":"a""#) && listed.contains(r#""inUse":true"#),
            "{listed}"
        );
        drop(hub);
        drop(extension);
    }

    #[test]
    fn a_batch_runs_in_order_and_stops_at_the_first_error() {
        let (hub, cancel, root) = (Hub::default(), AtomicBool::new(false), root("batch"));
        let extension = fake_extension(&hub, "a", echo);
        let batch = json::parse(
            r#"{"actions":[
                {"name":"navigate","input":{"url":"a.com","tabId":1}},
                {"name":"computer","input":{"action":"left_click","tabId":1,"fail":true}},
                {"name":"get_page_text","input":{"tabId":1}}
            ]}"#,
        )
        .unwrap();
        let answer = session(&hub, &root, None, &cancel).call("browser_batch", &batch);
        assert!(is_true(&answer, "isError"));
        let shown = texts(&answer);
        assert!(shown.contains("[1/3] navigate: ran navigate"), "{shown}");
        assert!(shown.contains("[2/3] computer: boom"), "{shown}");
        assert!(
            shown.ends_with("the remaining 1 action(s) did not run."),
            "{shown}"
        );
        assert_eq!(
            list(&answer, "content")
                .iter()
                .filter(|part| text(part, "type") == "image")
                .count(),
            1
        );
        assert!(!read_only("browser_batch", &batch));
        let reading = json::parse(r#"{"actions":[{"name":"read_page","input":{"tabId":1}},{"name":"computer","input":{"action":"screenshot","tabId":1}}]}"#).unwrap();
        assert!(read_only("browser_batch", &reading));
        drop(extension);
    }

    #[test]
    fn find_ranks_the_candidates_the_page_sent_or_lets_the_model_pick() {
        let (hub, cancel, root) = (Hub::default(), AtomicBool::new(false), root("find"));
        let _extension = fake_extension(&hub, "a", |_| {
            r#"{"candidates":[{"ref":"ref_1","role":"button","name":"Sign in","interactive":true},{"ref":"ref_2","role":"link","name":"Home"}]}"#.to_string()
        });
        let query = object(vec![
            ("query", string("sign in button")),
            ("tabId", number(1.0)),
        ]);
        let found = texts(&session(&hub, &root, None, &cancel).call("find", &query));
        assert!(
            found.starts_with("Found 1 matching element:") && found.contains("ref_1"),
            "{found}"
        );
        let ask: Ask = Arc::new(|_, _| Some(r#"{"refs":["ref_2"],"more":false}"#.to_string()));
        let picked = texts(&session(&hub, &root, Some(&ask), &cancel).call("find", &query));
        assert!(
            picked.contains("ref_2") && !picked.contains("ref_1"),
            "{picked}"
        );
    }

    #[test]
    fn several_browsers_need_a_choice_and_select_browser_makes_it() {
        let (hub, cancel, root) = (Hub::default(), AtomicBool::new(false), root("several"));
        let _a = fake_extension(&hub, "a", echo);
        let _b = fake_extension(&hub, "b", echo);
        let tabs = session(&hub, &root, None, &cancel).call("tabs_context_mcp", &object(vec![]));
        assert!(texts(&tabs).starts_with("Several browsers are connected"));
        let chosen = session(&hub, &root, None, &cancel)
            .call("select_browser", &object(vec![("deviceId", string("b"))]));
        assert!(
            texts(&chosen).starts_with("Selected browser \"Chrome\" (b)"),
            "{}",
            texts(&chosen)
        );
        let tabs = session(&hub, &root, None, &cancel).call("tabs_context_mcp", &object(vec![]));
        assert_eq!(texts(&tabs), "ran tabs_context_mcp");
        let missing = session(&hub, &root, None, &cancel)
            .call("select_browser", &object(vec![("deviceId", string("z"))]));
        assert!(is_true(&missing, "isError"));
    }
}
