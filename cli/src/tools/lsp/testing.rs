use super::config::Entry;
use super::frame::{Decoder, encode};
use json::Value;
use sdk::ToolCtx;
use sdk::ports::{Job, Output, Process, Progress, Shell};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use testkit::{Bench, Memory, Screen, Shelf};

#[derive(Default)]
struct State {
    queued: Vec<u8>,
    sent: Vec<Value>,
    rules: Vec<(String, String)>,
    ended: bool,
}

#[derive(Clone, Default)]
pub struct Wire(Arc<Mutex<State>>);

fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Wire {
    pub fn says(&self, message: &str) {
        let parsed = json::parse(message).unwrap();
        held(&self.0).queued.extend(encode(&parsed));
    }

    pub fn answers(&self, method: &str, reply: &str) {
        held(&self.0).rules.push((method.into(), reply.into()));
    }

    pub fn ends(&self) {
        held(&self.0).ended = true;
    }

    pub fn sent(&self) -> Vec<String> {
        held(&self.0).sent.iter().map(Value::to_json).collect()
    }

    pub fn methods(&self) -> Vec<String> {
        let sent = held(&self.0).sent.clone();
        let method = |each: &Value| each.get("method").and_then(Value::as_str).map(String::from);
        sent.iter().filter_map(method).collect()
    }
}

impl Process for Wire {
    fn write(&self, bytes: &[u8]) -> Result<(), String> {
        let mut decoder = Decoder::default();
        decoder.push(bytes);
        let message = decoder.next()?.unwrap();
        let method = message.get("method").and_then(Value::as_str).unwrap_or("");
        let mut state = held(&self.0);
        let rules: Vec<String> = state
            .rules
            .iter()
            .filter(|(name, _)| name == method)
            .map(|(_, reply)| reply.clone())
            .collect();
        for reply in rules {
            let reply = match message.get("id") {
                Some(id) => format!(
                    r#"{{"jsonrpc":"2.0","id":{},"result":{reply}}}"#,
                    id.to_json()
                ),
                None => reply,
            };
            state.queued.extend(encode(&json::parse(&reply).unwrap()));
        }
        state.sent.push(message);
        Ok(())
    }

    fn read(&self, _wait_ms: u64) -> Result<Vec<u8>, String> {
        let mut state = held(&self.0);
        if state.ended && state.queued.is_empty() {
            return Err("the process ended with status 127".into());
        }
        Ok(std::mem::take(&mut state.queued))
    }
}

#[derive(Default)]
pub struct Machine {
    pub wire: Wire,
    pub disk: Memory,
    pub screen: Screen,
    pub bench: Bench,
    pub shelf: Shelf,
    pub opened: Mutex<Vec<(String, String)>>,
}

impl Machine {
    pub fn ctx(&self) -> ToolCtx<'_> {
        ToolCtx {
            root: "/work",
            agent: "main",
            files: &self.disk,
            shell: self,
            front: &self.screen,
            http: &self.bench,
            clock: &self.bench,
            random: &self.bench,
            vault: &self.shelf,
            core: None,
        }
    }

    pub fn file(&self, path: &str, text: &str) {
        sdk::ports::Files::write(&self.disk, path, text).unwrap();
    }
}

impl Shell for Machine {
    fn run_with(
        &self,
        command: &str,
        folder: &str,
        timeout_ms: u64,
        env: &[(&str, &str)],
    ) -> Result<Output, String> {
        self.disk.run_with(command, folder, timeout_ms, env)
    }

    fn start(&self, command: &str, folder: &str) -> Result<String, String> {
        self.disk.start(command, folder)
    }

    fn read(&self, id: &str) -> Result<Progress, String> {
        Shell::read(&self.disk, id)
    }

    fn stop(&self, id: &str) -> Result<Progress, String> {
        self.disk.stop(id)
    }

    fn log(&self, id: &str) -> Result<String, String> {
        self.disk.log(id)
    }

    fn jobs(&self) -> Vec<Job> {
        self.disk.jobs()
    }

    fn open(&self, command: &str, folder: &str) -> Result<Box<dyn Process>, String> {
        held(&self.opened).push((command.into(), folder.into()));
        Ok(Box::new(self.wire.clone()))
    }
}

pub fn entry(language: &str, end: &str) -> Entry {
    Entry {
        language: language.into(),
        program: language.into(),
        command: format!("'{language}'"),
        extensions: vec![end.into()],
        timeout_ms: 1000,
    }
}
