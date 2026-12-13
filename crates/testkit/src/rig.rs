use crate::{Memory, Shelf, held};
use json::{Value, parse};
use sdk::ports::{
    Chunks, Clock, Files, Head, Headers, Http, Job, Output, Progress, Random, Reply, Shell, Watch,
};
use sdk::{Answer, Attempt, Decision, Front, Mode, Question, Show, Task, ToolCtx};
use std::collections::VecDeque;
use std::sync::Mutex;

#[derive(Default)]
pub struct ScriptedShell {
    replies: Mutex<VecDeque<Result<Output, String>>>,
    pub calls: Mutex<Vec<(String, String, u64)>>,
    pub started: Mutex<Vec<(String, String)>>,
    pub asked: Mutex<Vec<(String, bool)>>,
    progress: Mutex<VecDeque<Result<Progress, String>>>,
    pub listed: Mutex<Vec<Job>>,
    pub kept: Mutex<Vec<String>>,
    pub marked: Mutex<Vec<Vec<String>>>,
    pub stopped: Mutex<Vec<bool>>,
}

impl ScriptedShell {
    pub fn progresses(&self, reply: Result<Progress, String>) {
        held(&self.progress).push_back(reply);
    }

    fn next(&self, id: &str, stop: bool) -> Result<Progress, String> {
        held(&self.asked).push((id.into(), stop));
        held(&self.progress)
            .pop_front()
            .unwrap_or_else(|| Err("no scripted progress".into()))
    }
}

fn names(env: &[(&str, &str)]) -> Vec<String> {
    env.iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect()
}

impl Shell for ScriptedShell {
    fn run_with(
        &self,
        command: &str,
        folder: &str,
        timeout_ms: u64,
        env: &[(&str, &str)],
    ) -> Result<Output, String> {
        held(&self.marked).push(names(env));
        held(&self.calls).push((command.into(), folder.into(), timeout_ms));
        held(&self.replies)
            .pop_front()
            .unwrap_or_else(|| Err("no scripted reply".into()))
    }

    fn run_watched(
        &self,
        command: &str,
        folder: &str,
        timeout_ms: u64,
        env: &[(&str, &str)],
        watch: &Watch,
    ) -> Result<Output, String> {
        held(&self.stopped).push((watch.stop)());
        let reply = self.run_with(command, folder, timeout_ms, env)?;
        (watch.printed)(&reply.text);
        Ok(reply)
    }

    fn keep(&self, text: &str) -> Option<String> {
        let mut kept = held(&self.kept);
        kept.push(text.into());
        Some(format!("/tmp/output-{}.log", kept.len()))
    }

    fn start(&self, command: &str, folder: &str) -> Result<String, String> {
        self.start_with(command, folder, &[])
    }

    fn start_with(
        &self,
        command: &str,
        folder: &str,
        env: &[(&str, &str)],
    ) -> Result<String, String> {
        held(&self.marked).push(names(env));
        let mut started = held(&self.started);
        started.push((command.into(), folder.into()));
        Ok(format!("bg_{}", started.len()))
    }

    fn read(&self, id: &str) -> Result<Progress, String> {
        self.next(id, false)
    }

    fn stop(&self, id: &str) -> Result<Progress, String> {
        self.next(id, true)
    }

    fn log(&self, id: &str) -> Result<String, String> {
        Ok(format!("log of {id}"))
    }

    fn jobs(&self) -> Vec<Job> {
        held(&self.listed).clone()
    }
}

pub type Asked = (String, String, Vec<(String, String)>, bool);

#[derive(Default)]
pub struct RecordingFront {
    pub tasks: Mutex<Vec<Vec<(String, Task)>>>,
    pub running: Mutex<Vec<String>>,
    pub questions: Mutex<Vec<Asked>>,
    answers: Mutex<VecDeque<Option<Vec<Vec<String>>>>>,
    approvals: Mutex<VecDeque<Answer>>,
    pub alone: bool,
    pub cancelled: bool,
}

impl Front for RecordingFront {
    fn show(&self, event: &Show) {
        match event {
            Show::Tasks(tasks) => held(&self.tasks).push(tasks.to_vec()),
            Show::Running(text) => held(&self.running).push((*text).to_string()),
            _ => {}
        }
    }

    fn approve(&self, _request: &sdk::front::Request) -> Answer {
        held(&self.approvals).pop_front().unwrap_or(Answer::No)
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        held(&self.questions).extend(questions.iter().map(|question| {
            (
                question.header.into(),
                question.text.into(),
                question.choices.to_vec(),
                question.multi,
            )
        }));
        held(&self.answers).pop_front().flatten()
    }

    fn cancelled(&self) -> bool {
        self.cancelled
    }

    fn attended(&self) -> bool {
        !self.alone
    }
}

pub type Sent = (String, Vec<(String, String)>, String);
type Said = (Reply, Vec<(String, String)>);

#[derive(Default)]
pub struct ScriptedHttp {
    replies: Mutex<VecDeque<Said>>,
    pub calls: Mutex<Vec<Sent>>,
}

impl ScriptedHttp {
    pub fn says(&self, status: u16, body: &str, headers: &[(&str, &str)]) {
        let reply = Reply {
            status,
            body: body.to_string(),
        };
        let owned = |(name, value): &(&str, &str)| ((*name).to_string(), (*value).to_string());
        let headers = headers.iter().map(owned).collect();
        held(&self.replies).push_back((reply, headers));
    }

    fn next(&self, url: &str, headers: &Headers, body: &str) -> Result<(Reply, Head), String> {
        let sent = (url.to_string(), headers.to_vec(), body.to_string());
        held(&self.calls).push(sent);
        let next = held(&self.replies).pop_front();
        let (reply, headers) = next.ok_or_else(|| "no scripted reply".to_string())?;
        let head = Head {
            status: reply.status,
            headers,
        };
        Ok((reply, head))
    }
}

impl Http for ScriptedHttp {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        self.next(url, headers, body).map(|(reply, _)| reply)
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        self.post(url, headers, "")
    }

    fn put(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        self.post(url, headers, &format!("PUT {body}"))
    }

    fn post_bytes(&self, url: &str, headers: &Headers, body: &[u8]) -> Result<Reply, String> {
        self.post(url, headers, &String::from_utf8_lossy(body))
    }

    fn stream(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        let (reply, head) = self.next(url, headers, body)?;
        chunks(&head, reply.body.as_bytes());
        Ok(head)
    }
}

pub const NOW_MS: i64 = 1_700_000_000_123;
pub const UUID: &str = "00010203-0405-0607-0809-0a0b0c0d0e0f";

pub struct Fixed;

impl Clock for Fixed {
    fn now_ms(&self) -> i64 {
        NOW_MS
    }

    fn sleep(&self, _seconds: u64) {}
}

impl Random for Fixed {
    fn token(&self, length: usize) -> String {
        "t".repeat(length)
    }

    fn uuid(&self) -> String {
        UUID.to_string()
    }
}

#[derive(Default)]
pub struct Rig {
    pub files: Memory,
    pub shell: ScriptedShell,
    pub front: RecordingFront,
    pub http: ScriptedHttp,
    pub vault: Shelf,
}

impl Rig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn http_says(self, status: u16, body: &str) -> Self {
        self.http.says(status, body, &[]);
        self
    }

    pub fn with_file(self, path: &str, text: &str) -> Self {
        let _ = self.files.write(path, text);
        self
    }

    pub fn shell_says(self, reply: Result<Output, String>) -> Self {
        held(&self.shell.replies).push_back(reply);
        self
    }

    pub fn cancelled(mut self) -> Self {
        self.front.cancelled = true;
        self
    }

    pub fn alone(mut self) -> Self {
        self.front.alone = true;
        self
    }

    pub fn person_answers(self, answer: Option<Vec<Vec<String>>>) -> Self {
        held(&self.front.answers).push_back(answer);
        self
    }

    pub fn ctx(&self) -> ToolCtx<'_> {
        ToolCtx {
            root: "/work",
            agent: "main",
            files: &self.files,
            shell: &self.shell,
            front: &self.front,
            http: &self.http,
            clock: &Fixed,
            random: &Fixed,
            vault: &self.vault,
        }
    }

    pub fn content(&self, path: &str) -> String {
        Files::read(&self.files, path).unwrap_or_default()
    }
}

pub fn args(text: &str) -> Value {
    parse(text).unwrap_or(Value::Null)
}

pub fn decide(mode: &dyn Mode, read_only: bool, edits: bool) -> Decision {
    let args = Value::Null;
    mode.decide(&Attempt {
        tool: "t",
        args: &args,
        read_only,
        edits,
        paths: &[],
        root: "/work",
        files: &Memory::default(),
        skill: None,
    })
}
