use json::{Value, parse};
use sdk::ports::{
    Chunks, Clock, Entry, Files, Head, Headers, Http, Job, Output, Progress, Random, Reply, Shell,
};
use sdk::{Answer, Front, Question, Show, Task, ToolCtx};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

#[derive(Default)]
pub struct MemoryFiles {
    map: Mutex<BTreeMap<String, String>>,
}

impl Files for MemoryFiles {
    fn read(&self, path: &str) -> Result<String, String> {
        let map = self.map.lock().unwrap();
        map.get(path)
            .cloned()
            .ok_or_else(|| format!("{path} does not exist"))
    }

    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        self.map.lock().unwrap().insert(path.into(), text.into());
        Ok(())
    }

    fn append(&self, path: &str, text: &str) -> Result<(), String> {
        let mut map = self.map.lock().unwrap();
        map.entry(path.into()).or_default().push_str(text);
        Ok(())
    }

    fn list(&self, folder: &str) -> Result<Vec<Entry>, String> {
        let prefix = format!("{}/", folder.trim_end_matches('/'));
        let map = self.map.lock().unwrap();
        let mut entries: Vec<Entry> = Vec::new();
        for path in map.keys().filter(|path| path.starts_with(&prefix)) {
            let rest = &path[prefix.len()..];
            let (child, folder) = match rest.split_once('/') {
                Some((first, _)) => (format!("{prefix}{first}"), true),
                None => (path.clone(), false),
            };
            if !entries.iter().any(|entry| entry.path == child) {
                entries.push(Entry {
                    path: child,
                    folder,
                });
            }
        }
        if entries.is_empty() {
            return Err(format!("{folder} is not a folder with files"));
        }
        Ok(entries)
    }

    fn exists(&self, path: &str) -> bool {
        self.map.lock().unwrap().contains_key(path)
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        self.map.lock().unwrap().remove(path);
        Ok(())
    }
}

#[derive(Default)]
pub struct ScriptedShell {
    replies: Mutex<VecDeque<Result<Output, String>>>,
    pub calls: Mutex<Vec<(String, String, u64)>>,
    pub started: Mutex<Vec<(String, String)>>,
    pub asked: Mutex<Vec<(String, bool)>>,
    progress: Mutex<VecDeque<Result<Progress, String>>>,
    pub listed: Mutex<Vec<Job>>,
}

impl ScriptedShell {
    pub fn progresses(&self, reply: Result<Progress, String>) {
        self.progress.lock().unwrap().push_back(reply);
    }

    fn next(&self, id: &str, stop: bool) -> Result<Progress, String> {
        self.asked.lock().unwrap().push((id.into(), stop));
        self.progress
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err("no scripted progress".into()))
    }
}

impl Shell for ScriptedShell {
    fn run(&self, command: &str, folder: &str, timeout_ms: u64) -> Result<Output, String> {
        self.calls
            .lock()
            .unwrap()
            .push((command.into(), folder.into(), timeout_ms));
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err("no scripted reply".into()))
    }

    fn start(&self, command: &str, folder: &str) -> Result<String, String> {
        let mut started = self.started.lock().unwrap();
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
        self.listed.lock().unwrap().clone()
    }
}

pub type Asked = (String, Vec<(String, String)>, bool);

#[derive(Default)]
pub struct RecordingFront {
    pub tasks: Mutex<Vec<Vec<(String, Task)>>>,
    pub questions: Mutex<Vec<Asked>>,
    answers: Mutex<VecDeque<Option<Vec<String>>>>,
    approvals: Mutex<VecDeque<Answer>>,
}

impl Front for RecordingFront {
    fn show(&self, event: &Show) {
        if let Show::Tasks(tasks) = event {
            self.tasks.lock().unwrap().push(tasks.to_vec());
        }
    }

    fn approve(&self, _request: &sdk::front::Request) -> Answer {
        self.approvals
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Answer::No)
    }

    fn ask(&self, question: &Question) -> Option<Vec<String>> {
        self.questions.lock().unwrap().push((
            question.text.into(),
            question.choices.to_vec(),
            question.multi,
        ));
        self.answers.lock().unwrap().pop_front().flatten()
    }

    fn cancelled(&self) -> bool {
        false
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
        self.replies.lock().unwrap().push_back((reply, headers));
    }

    fn next(&self, url: &str, headers: &Headers, body: &str) -> Result<(Reply, Head), String> {
        let sent = (url.to_string(), headers.to_vec(), body.to_string());
        self.calls.lock().unwrap().push(sent);
        let next = self.replies.lock().unwrap().pop_front();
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

pub struct Rig {
    pub files: MemoryFiles,
    pub shell: ScriptedShell,
    pub front: RecordingFront,
    pub http: ScriptedHttp,
}

impl Rig {
    pub fn new() -> Self {
        Rig {
            files: MemoryFiles::default(),
            shell: ScriptedShell::default(),
            front: RecordingFront::default(),
            http: ScriptedHttp::default(),
        }
    }

    pub fn http_says(self, status: u16, body: &str) -> Self {
        self.http.says(status, body, &[]);
        self
    }

    pub fn with_file(self, path: &str, text: &str) -> Self {
        self.files.write(path, text).unwrap();
        self
    }

    pub fn shell_says(self, reply: Result<Output, String>) -> Self {
        self.shell.replies.lock().unwrap().push_back(reply);
        self
    }

    pub fn person_answers(self, answer: Option<Vec<String>>) -> Self {
        self.front.answers.lock().unwrap().push_back(answer);
        self
    }

    pub fn ctx(&self) -> ToolCtx<'_> {
        ToolCtx {
            root: "/work",
            files: &self.files,
            shell: &self.shell,
            front: &self.front,
            http: &self.http,
            clock: &Fixed,
            random: &Fixed,
        }
    }

    pub fn content(&self, path: &str) -> String {
        self.files.read(path).unwrap()
    }
}

pub fn args(text: &str) -> Value {
    parse(text).unwrap()
}
