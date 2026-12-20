use json::Value;
use sdk::hook::{Core, Event, HookResult, Llm};
use sdk::ports::{Entry, Files};
use sdk::{Message, ToolCtx};
use std::sync::Mutex;

pub type Asked = (String, Option<String>, Option<String>, Vec<Message>);

pub struct Answering {
    pub messages: Vec<Message>,
    pub answer: String,
    pub asked: Mutex<Vec<Asked>>,
}

impl Answering {
    pub fn new(messages: Vec<Message>, answer: &str) -> Self {
        Answering {
            messages,
            answer: answer.to_string(),
            asked: Mutex::new(Vec::new()),
        }
    }

    pub fn lent<'a>(&'a self, ctx: ToolCtx<'a>) -> ToolCtx<'a> {
        ToolCtx {
            core: Some(self),
            ..ctx
        }
    }
}

impl Core for Answering {
    fn messages(&self) -> Vec<Message> {
        self.messages.clone()
    }

    fn skills(&self) -> Vec<String> {
        Vec::new()
    }

    fn llm(&self, request: Llm) -> Result<String, String> {
        let seen = (
            request.label.to_string(),
            request.model.map(str::to_string),
            request.system.map(str::to_string),
            request.messages,
        );
        self.asked.lock().unwrap().push(seen);
        Ok(self.answer.clone())
    }

    fn tool(&self, _name: &str, _args: &Value) -> Result<String, String> {
        Err("no tool in this test".to_string())
    }

    fn fire(&self, _event: &Event) -> HookResult {
        HookResult::default()
    }
}

#[derive(Default)]
pub struct Links {
    pub disk: testkit::Memory,
    links: Mutex<Vec<(String, String)>>,
}

impl Links {
    pub fn link(&self, from: &str, to: &str) {
        let mut links = self.links.lock().unwrap();
        links.push((from.to_string(), to.to_string()));
    }

    fn landing(&self, path: &str) -> String {
        let links = self.links.lock().unwrap().clone();
        let mut path = path.trim_end_matches('/').to_string();
        for _ in 0..40 {
            let through = links.iter().find_map(|(from, to)| {
                let rest = path.strip_prefix(from.as_str())?;
                (rest.is_empty() || rest.starts_with('/')).then(|| format!("{to}{rest}"))
            });
            match through {
                Some(next) => path = next,
                None => break,
            }
        }
        path
    }

    fn named(&self, folder: &str) -> Vec<Entry> {
        let links = self.links.lock().unwrap().clone();
        let inside = format!("{}/", folder.trim_end_matches('/'));
        links
            .iter()
            .filter(|(from, _)| {
                from.strip_prefix(&inside)
                    .is_some_and(|name| !name.contains('/'))
            })
            .map(|(from, to)| Entry {
                path: from.clone(),
                folder: self.disk.list(&self.landing(to)).is_ok(),
            })
            .collect()
    }
}

impl Files for Links {
    fn read(&self, path: &str) -> Result<String, String> {
        self.disk.read(&self.landing(path))
    }
    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        self.disk.write(&self.landing(path), text)
    }
    fn append(&self, path: &str, text: &str) -> Result<(), String> {
        self.disk.append(&self.landing(path), text)
    }
    fn list(&self, folder: &str) -> Result<Vec<Entry>, String> {
        let real = self.landing(folder);
        let inside = format!("{}/", folder.trim_end_matches('/'));
        let mut entries: Vec<Entry> = self
            .disk
            .list(&real)
            .unwrap_or_default()
            .into_iter()
            .map(|entry| Entry {
                path: entry.path.replacen(&format!("{real}/"), &inside, 1),
                folder: entry.folder,
            })
            .chain(self.named(folder))
            .collect();
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        entries.dedup();
        match entries.is_empty() {
            true => Err(format!("{folder} is not a folder with files")),
            false => Ok(entries),
        }
    }
    fn exists(&self, path: &str) -> bool {
        self.disk.exists(&self.landing(path))
    }
    fn remove(&self, path: &str) -> Result<(), String> {
        self.disk.remove(path)
    }
    fn real(&self, path: &str) -> String {
        self.landing(path)
    }
}
