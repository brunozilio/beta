use json::{Value, parse};
use sdk::ports::{Entry, Files, Output, Shell};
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

pub struct Rig {
    pub files: MemoryFiles,
    pub shell: ScriptedShell,
    pub front: RecordingFront,
}

impl Rig {
    pub fn new() -> Self {
        Rig {
            files: MemoryFiles::default(),
            shell: ScriptedShell::default(),
            front: RecordingFront::default(),
        }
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
        }
    }

    pub fn content(&self, path: &str) -> String {
        self.files.read(path).unwrap()
    }
}

pub fn args(text: &str) -> Value {
    parse(text).unwrap()
}
