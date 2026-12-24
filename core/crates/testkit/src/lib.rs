mod configured;
mod kept;
mod rig;
mod shelf;
mod signed;
#[cfg(test)]
mod tests;
pub mod workflow;

pub use configured::configured;
pub use kept::Kept;
pub use rig::{
    Asked, Fixed, NOW_MS, RecordingFront, Rig, ScriptedHttp, ScriptedShell, Sent, UUID, args,
};
pub use shelf::Shelf;
pub use signed::{Signins, Unsigned};

use json::Value;
use sdk::front::Request as Approval;
use sdk::ports::{
    Arrival, Browser, Callback, Chunks, Clock, Entry, Environment, Files, Head, Headers, Http, Job,
    Listening, Output, Progress, Random, Reply, Shell, Watch,
};
use sdk::price::{CacheWrite, Dated, Price, Prices, Rates};
use sdk::provider::Access;
use sdk::{
    Answer, Block, Call, Config, Ctx, EncodeInput, Event, Form, Frame, Framing, Front, Info, Kind,
    Message, Page, Platform, Provider, Question, Refusal, Refused, Request, Role, Session, Setting,
    Settings, Show, State, StopReason, TokenAnswer, Tokens, Turn, Usage,
};
use std::collections::BTreeMap;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

const UNUSED: &str = "this test does not use that port";

pub(crate) fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn turn() -> Turn {
    Turn {
        model: "model-1".to_string(),
        system: "Help.".to_string(),
        messages: vec![said("hello")],
        tools: Vec::new(),
        effort: "medium".to_string(),
        max_tokens: 1000,
        intent: None,
        conversation: "c1".to_string(),
    }
}

pub fn said(text: &str) -> Message {
    Message {
        role: Role::User,
        blocks: vec![Block::Text(text.to_string())],
    }
}

#[derive(Default)]
pub struct Screen {
    shown: Mutex<Vec<String>>,
    answers: Mutex<VecDeque<Answer>>,
    cancelled: AtomicBool,
    alone: AtomicBool,
    cancel_at: AtomicUsize,
    halted: Mutex<Vec<String>>,
    told: Mutex<Vec<(String, String)>>,
}

impl Screen {
    fn lines(&self, mark: &str) -> Vec<String> {
        let shown = held(&self.shown);
        let rest = |line: &String| line.strip_prefix(mark).map(str::to_string);
        shown.iter().filter_map(rest).collect()
    }

    pub fn said(&self) -> String {
        self.lines("text:").concat()
    }

    pub fn thought(&self) -> String {
        self.lines("thinking:").concat()
    }

    pub fn notes(&self) -> Vec<String> {
        self.lines("note:")
    }

    pub fn running(&self) -> Vec<String> {
        self.lines("running:")
    }

    pub fn results(&self) -> Vec<String> {
        self.lines("result:")
    }

    pub fn calls(&self) -> Vec<String> {
        self.lines("call:")
    }

    pub fn agents(&self) -> Vec<String> {
        self.lines("agent:")
    }

    pub fn approvals(&self) -> Vec<String> {
        self.lines("approve:")
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn answer(&self, answer: Answer) {
        held(&self.answers).push_back(answer);
    }

    pub fn leave(&self) {
        self.alone.store(true, Ordering::SeqCst);
    }

    pub fn stop(&self, id: &str) {
        held(&self.halted).push(id.to_string());
    }

    pub fn tell(&self, id: &str, text: &str) {
        held(&self.told).push((id.to_string(), text.to_string()));
    }

    pub fn cancel_after_shows(&self, count: usize) {
        self.cancel_at.store(count, Ordering::SeqCst);
    }
}

impl Front for Screen {
    fn show(&self, event: &Show) {
        let line = match event {
            Show::Text(text) => format!("text:{text}"),
            Show::Thinking(text) => format!("thinking:{text}"),
            Show::Note(text) => format!("note:{text}"),
            Show::Running(text) => format!("running:{text}"),
            Show::Call { name, .. } => format!("call:{name}"),
            Show::Result { name, ok, text, .. } => format!("result:{name}:{ok}:{text}"),
            Show::AgentStart { agent, label, .. } => format!("agent:start:{agent}:{label}"),
            Show::AgentStep { id, step, .. } => format!("agent:step:{id}:{step}"),
            Show::AgentText { id, text } => format!("agent:text:{id}:{text}"),
            Show::AgentResult { id, ok, text } => format!("agent:result:{id}:{ok}:{text}"),
            Show::AgentDone { id, ok, text, .. } => format!("agent:done:{id}:{ok}:{text}"),
            _ => "other:".to_string(),
        };
        let mut shown = held(&self.shown);
        shown.push(line);
        let limit = self.cancel_at.load(Ordering::SeqCst);
        if limit > 0 && shown.len() >= limit {
            self.cancelled.store(true, Ordering::SeqCst);
        }
    }

    fn approve(&self, request: &Approval) -> Answer {
        let from = request.from.map(|from| format!(" from {from}"));
        let asked = format!("approve:{}{}", request.tool, from.unwrap_or_default());
        held(&self.shown).push(asked);
        held(&self.answers).pop_front().unwrap_or(Answer::No)
    }

    fn ask(&self, _questions: &[Question]) -> Option<Vec<Vec<String>>> {
        None
    }

    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    fn attended(&self) -> bool {
        !self.alone.load(Ordering::SeqCst)
    }

    fn stopped(&self, id: &str) -> bool {
        held(&self.halted).iter().any(|each| each == id)
    }

    fn heard(&self, id: &str) -> Option<String> {
        let mut told = held(&self.told);
        let (heard, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut *told)
            .into_iter()
            .partition(|(to, _)| to == id);
        *told = kept;
        let words: Vec<String> = heard.into_iter().map(|(_, text)| text).collect();
        (!words.is_empty()).then(|| words.join("\n\n"))
    }
}

#[derive(Default)]
pub struct Bench {
    answers: Mutex<VecDeque<(u16, Vec<String>)>>,
    replies: Mutex<VecDeque<(u16, String)>>,
    requests: Mutex<Vec<String>>,
    slept: AtomicU64,
    now: AtomicI64,
    settings: Settings,
}

impl Bench {
    pub fn at(&self, ms: i64) {
        self.now.store(ms, Ordering::SeqCst);
    }

    pub fn ctx(&self) -> Ctx<'_> {
        const PLATFORM: &Platform = &Platform {
            os: String::new(),
            arch: String::new(),
        };
        Ctx {
            settings: &self.settings,
            platform: PLATFORM,
            http: self,
            clock: self,
            random: self,
            browser: self,
            callback: self,
        }
    }

    pub fn answer(&self, status: u16, chunks: &[&str]) {
        let chunks = chunks.iter().map(|chunk| (*chunk).to_string()).collect();
        held(&self.answers).push_back((status, chunks));
    }

    pub fn reply(&self, status: u16, body: &str) {
        held(&self.replies).push_back((status, body.to_string()));
    }

    pub fn requests(&self) -> Vec<String> {
        held(&self.requests).clone()
    }

    pub fn slept(&self) -> u64 {
        self.slept.load(Ordering::SeqCst)
    }
}

impl Http for Bench {
    fn post(&self, _url: &str, _headers: &Headers, _body: &str) -> Result<Reply, String> {
        let (status, body) = held(&self.replies).pop_front().ok_or(UNUSED)?;
        Ok(Reply { status, body })
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        self.post(url, headers, "")
    }

    fn stream(
        &self,
        _url: &str,
        _headers: &Headers,
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        held(&self.requests).push(body.to_string());
        let next = held(&self.answers).pop_front();
        let (status, pieces) = next.ok_or("the connection dropped; check the network")?;
        let head = Head {
            status,
            headers: Vec::new(),
        };
        for piece in pieces {
            if !chunks(&head, piece.as_bytes()) {
                break;
            }
        }
        Ok(head)
    }
}

impl Clock for Bench {
    fn now_ms(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }

    fn sleep(&self, seconds: u64) {
        self.slept.fetch_add(seconds, Ordering::SeqCst);
    }
}

impl Random for Bench {
    fn token(&self, length: usize) -> String {
        "t".repeat(length)
    }

    fn uuid(&self) -> String {
        "00000000-0000-4000-8000-000000000000".to_string()
    }
}

impl Browser for Bench {
    fn open(&self, _url: &str, _code: Option<&str>) -> Result<(), String> {
        Err(UNUSED.to_string())
    }
}

impl Callback for Bench {
    fn listen(&self, _port: u16, _path: &str) -> Result<Listening, String> {
        Err(UNUSED.to_string())
    }

    fn next(&self, _listener: usize, _state: &str, _others: &[&str]) -> Result<Arrival, String> {
        Err(UNUSED.to_string())
    }

    fn code(&self, _answer: usize) -> Result<String, String> {
        Err(UNUSED.to_string())
    }

    fn redirect(&self, _answer: usize, _to: &str) -> Result<(), String> {
        Err(UNUSED.to_string())
    }

    fn finish(&self, _answer: usize, _error: Option<&str>) -> Result<(), String> {
        Err(UNUSED.to_string())
    }
}

#[derive(Default)]
pub struct Memory {
    alone: Mutex<()>,
    files: Mutex<BTreeMap<String, String>>,
    commands: Mutex<Vec<String>>,
    folders: Mutex<Vec<String>>,
    environments: Mutex<Vec<Vec<(String, String)>>>,
    outputs: Mutex<VecDeque<Output>>,
    jobs: Mutex<Vec<Job>>,
    endings: Mutex<Vec<(String, i32)>>,
    variables: Mutex<BTreeMap<String, String>>,
    names: Mutex<BTreeMap<String, u64>>,
}

impl Memory {
    pub fn commands(&self) -> Vec<String> {
        held(&self.commands).clone()
    }

    pub fn folders(&self) -> Vec<String> {
        held(&self.folders).clone()
    }

    pub fn environments(&self) -> Vec<Vec<(String, String)>> {
        held(&self.environments).clone()
    }

    pub fn set_links(&self, path: &str, names: u64) {
        held(&self.names).insert(path.to_string(), names);
    }

    pub fn set_var(&self, name: &str, value: &str) {
        held(&self.variables).insert(name.to_string(), value.to_string());
    }

    pub fn output(&self, status: i32, text: &str) {
        held(&self.outputs).push_back(Output {
            status,
            text: text.to_string(),
        });
    }
}

impl Environment for Memory {
    fn var(&self, name: &str) -> Option<String> {
        let found = held(&self.variables).get(name).cloned();
        found.filter(|value| !value.is_empty())
    }
}

impl Files for Memory {
    fn read(&self, path: &str) -> Result<String, String> {
        let found = held(&self.files).get(path).cloned();
        found.ok_or_else(|| format!("{path} does not exist"))
    }

    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        held(&self.files).insert(path.to_string(), text.to_string());
        Ok(())
    }

    fn write_bytes(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.write(path, &String::from_utf8_lossy(bytes))
    }

    fn append(&self, path: &str, text: &str) -> Result<(), String> {
        held(&self.files)
            .entry(path.to_string())
            .or_default()
            .push_str(text);
        Ok(())
    }

    fn list(&self, folder: &str) -> Result<Vec<Entry>, String> {
        let inside = format!("{}/", folder.trim_end_matches('/'));
        let files = held(&self.files);
        let entry = |path: &String| {
            let rest = path.strip_prefix(&inside)?;
            let name = rest.split('/').next().unwrap_or(rest);
            Some(Entry {
                path: format!("{inside}{name}"),
                folder: rest.contains('/'),
            })
        };
        let mut entries: Vec<Entry> = files.keys().filter_map(entry).collect();
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        entries.dedup();
        if entries.is_empty() {
            return Err(format!("{folder} is not a folder with files"));
        }
        Ok(entries)
    }

    fn exists(&self, path: &str) -> bool {
        let files = held(&self.files);
        let inside = format!("{}/", path.trim_end_matches('/'));
        files.contains_key(path) || files.keys().any(|known| known.starts_with(&inside))
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        held(&self.files).remove(path);
        Ok(())
    }

    fn alone(&self, _path: &str, _wait_ms: u64, work: &mut dyn FnMut()) -> Result<bool, String> {
        let _one = held(&self.alone);
        work();
        Ok(true)
    }

    fn links(&self, path: &str) -> Result<u64, String> {
        if !held(&self.files).contains_key(path) {
            return Err(format!(
                "{path} is not a file, so it has no names to count; name a file that exists"
            ));
        }
        Ok(held(&self.names).get(path).copied().unwrap_or(1))
    }
}

impl Memory {
    pub fn end(&self, id: &str, status: i32) {
        let mut jobs = held(&self.jobs);
        for job in jobs.iter_mut().filter(|job| job.id == id) {
            job.exit = Some(status);
        }
    }

    pub fn end_when_a_command_runs(&self, id: &str, status: i32) {
        held(&self.endings).push((id.to_string(), status));
    }

    fn job(&self, id: &str, stop: bool) -> Result<Progress, String> {
        let mut jobs = held(&self.jobs);
        let job = jobs
            .iter_mut()
            .find(|job| job.id == id)
            .ok_or_else(|| format!("no background command has the id {id}"))?;
        if stop && job.exit.is_none() {
            job.exit = Some(-1);
        }
        let text = held(&self.outputs).pop_front().map(|out| out.text);
        Ok(Progress {
            text: text.unwrap_or_default(),
            exit: job.exit,
        })
    }
}

impl Shell for Memory {
    fn run_with(
        &self,
        command: &str,
        folder: &str,
        _timeout_ms: u64,
        env: &[(&str, &str)],
    ) -> Result<Output, String> {
        held(&self.commands).push(command.to_string());
        held(&self.folders).push(folder.to_string());
        let pairs = env
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()));
        held(&self.environments).push(pairs.collect());
        let endings = std::mem::take(&mut *held(&self.endings));
        for (id, status) in endings {
            self.end(&id, status);
        }
        let scripted = held(&self.outputs).pop_front();
        Ok(scripted.unwrap_or(Output {
            status: 0,
            text: String::new(),
        }))
    }

    fn run_watched(
        &self,
        command: &str,
        folder: &str,
        timeout_ms: u64,
        env: &[(&str, &str)],
        watch: &Watch,
    ) -> Result<Output, String> {
        let output = self.run_with(command, folder, timeout_ms, env)?;
        (watch.printed)(&output.text);
        Ok(output)
    }

    fn start_with(
        &self,
        command: &str,
        folder: &str,
        env: &[(&str, &str)],
    ) -> Result<String, String> {
        let pairs = env
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()));
        held(&self.environments).push(pairs.collect());
        self.start(command, folder)
    }

    fn start(&self, command: &str, _folder: &str) -> Result<String, String> {
        held(&self.commands).push(command.to_string());
        let mut jobs = held(&self.jobs);
        let id = format!("bg_{}", jobs.len() + 1);
        jobs.push(Job {
            id: id.clone(),
            command: command.to_string(),
            exit: None,
        });
        Ok(id)
    }

    fn read(&self, id: &str) -> Result<Progress, String> {
        self.job(id, false)
    }

    fn stop(&self, id: &str) -> Result<Progress, String> {
        self.job(id, true)
    }

    fn log(&self, id: &str) -> Result<String, String> {
        let known = held(&self.jobs).iter().any(|job| job.id == id);
        known
            .then(String::new)
            .ok_or_else(|| format!("no background command has the id {id}"))
    }

    fn jobs(&self) -> Vec<Job> {
        held(&self.jobs).clone()
    }
}

pub struct Lines;

fn event(frame: &Frame) -> Vec<Event> {
    let Frame::Json(value) = frame else {
        return Vec::new();
    };
    if let Some(text) = value.get("text").and_then(Value::as_str) {
        return vec![Event::Text(text.to_string())];
    }
    if let Some(name) = value.get("call").and_then(Value::as_str) {
        let block = Block::ToolUse {
            id: value
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("call-1")
                .to_string(),
            name: name.to_string(),
            input: value
                .get("input")
                .cloned()
                .unwrap_or(Value::Object(Vec::new())),
        };
        return vec![Event::Block(block), Event::Stop(StopReason::ToolUse)];
    }
    if let Some(output) = value.get("output").and_then(Value::as_f64) {
        let input = value.get("input").and_then(Value::as_f64);
        return vec![Event::Usage(Usage {
            input: Some(input.map_or(10, |input| input as u64)),
            output: Some(output as u64),
            cache_read: value
                .get("cache_read")
                .and_then(Value::as_f64)
                .map(|n| n as u64),
            credits: value.get("credits").and_then(Value::as_f64),
            ..Usage::default()
        })];
    }
    if value.get("error").is_some() {
        return vec![Event::Error(Refusal::new(Kind::TooLong, "too long"))];
    }
    if value.get("refused").is_some() {
        return vec![Event::Stop(StopReason::Refusal)];
    }
    vec![Event::Done]
}

impl Provider for Lines {
    fn info(&self) -> Info {
        Info {
            id: "lines",
            name: "Lines",
            label: "Lines",
            access: Access::Key,
            window: 1000,
            framing: Framing::Ndjson,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        &[Setting {
            key: sdk::settings::MAX_OUTPUT_TOKENS,
            default: "1000",
        }]
    }

    fn base(&self, _ctx: &Ctx, _config: &Config) -> String {
        "test://lines".to_string()
    }

    fn pricing(&self) -> sdk::Pricing {
        let price = Price {
            rates: Rates {
                input: 1.0,
                output: 2.0,
                cache_read: 0.1,
                cache_write: CacheWrite::Flat(1.25),
            },
            tiers: Vec::new(),
        };
        let dated = vec![Dated { from: None, price }];
        sdk::Pricing {
            prices: Prices(vec![("m1".to_string(), dated)]),
            ..sdk::Pricing::default()
        }
    }

    fn headers(&self, _ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        vec![("authorization".to_string(), config.api_key.clone())]
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        let tools: Vec<Value> = input
            .turn
            .tools
            .iter()
            .map(|tool| Value::String(tool.name.clone()))
            .collect();
        let body = Value::Object(vec![
            (
                "messages".to_string(),
                Value::Number(input.turn.messages.len() as f64),
            ),
            ("tools".to_string(), Value::Array(tools)),
            ("model".to_string(), Value::String(input.turn.model.clone())),
            (
                "max_tokens".to_string(),
                Value::Number(input.turn.max_tokens as f64),
            ),
            (
                "effort".to_string(),
                Value::String(input.turn.effort.clone()),
            ),
            (
                "system".to_string(),
                Value::String(input.turn.system.clone()),
            ),
            (
                "conversation".to_string(),
                Value::String(input.turn.conversation.clone()),
            ),
            (
                "cache".to_string(),
                Value::String(format!("{:?}", input.turn.cache())),
            ),
        ]);
        Ok(Request {
            url: format!("{}/turn", input.base),
            headers: self.headers(ctx, input.config),
            body,
            state: State::new(()),
            framing: Framing::Ndjson,
        })
    }

    fn frame(
        &self,
        _state: &mut State,
        frames: &[Frame],
        _end: bool,
    ) -> Result<Vec<Event>, String> {
        Ok(frames.iter().flat_map(event).collect())
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        let kind = match refused.status {
            401 => Kind::Unauthorized,
            529 => Kind::Overloaded,
            _ => Kind::Provider,
        };
        Refusal::new(
            kind,
            format!("the model answered {}: {}", refused.status, refused.body),
        )
    }

    fn catalog(&self, _ctx: &Ctx, _config: &Config, _after: &str) -> Result<Option<Call>, String> {
        Ok(None)
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, _value: &Value) -> Result<Page, String> {
        Ok(Page::default())
    }

    fn session(&self) -> Option<&dyn Session> {
        Some(self)
    }
}

impl Session for Lines {
    fn refresh(&self, _ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        Some(Form {
            url: "test://lines/token".to_string(),
            content_type: "application/x-www-form-urlencoded",
            body: format!("refresh_token={}", previous.refresh_token),
            headers: Vec::new(),
        })
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        Ok(Tokens {
            access_token: answer.body.to_string(),
            ..Tokens::default()
        })
    }
}
