mod configured;
mod listing;
pub(crate) mod lock;
mod mended;
mod overlay;
mod owned;
mod personal;
mod records;
mod saving;
mod unlent;
mod usage;
mod vault;

use json::Value;
use sdk::ports::Files;
use sdk::transcript::message_json;
use sdk::{Block, Message};

pub use configured::{configured, configured_for};
pub use listing::Summary;
pub use overlay::Overlaid;
pub use personal::{Personal, PersonalStore, PersonalVault, Source};
pub use records::{Tally, fingerprint};
pub use saving::saving;
pub use unlent::Unlent;
pub use usage::{usage, whose};
pub use vault::JsonVault;

const CONFIG: &str = "config.json";
const SESSIONS: &str = "sessions";

pub struct JsonFiles<'a> {
    pub files: &'a dyn Files,
    pub home: String,
}

pub(crate) fn safe(id: &str) -> Result<&str, String> {
    let allowed = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
    if !id.is_empty() && id.chars().all(allowed) {
        Ok(id)
    } else {
        Err(format!(
            "`{id}` is not a session id; pick one from the list"
        ))
    }
}

fn lines(messages: &[Message]) -> String {
    let line = |message: &Message| message_json(message).to_json() + "\n";
    messages.iter().map(line).collect()
}

pub const KEYS: [&str; 8] = [
    "insights",
    "suggest",
    "meter",
    "code_mode",
    "hooks",
    "connectors",
    "environment",
    "telemetry",
];

pub trait Store: Send + Sync {
    fn config(&self) -> Result<Option<Value>, String>;
    fn save_config(&self, config: &Value) -> Result<(), String>;
    fn location(&self) -> String;
}

pub fn location(home: &str) -> String {
    format!("{home}/{CONFIG}")
}

pub fn hooks(home: &str, person: Option<&Personal>) -> Vec<Box<dyn sdk::Hook>> {
    let mut hooks = saving(home);
    hooks.extend(usage(home, person));
    hooks
}

pub fn kept<'a>(files: &'a dyn Files, home: &str) -> JsonFiles<'a> {
    JsonFiles {
        files,
        home: home.to_string(),
    }
}

impl JsonFiles<'_> {
    fn config_path(&self) -> String {
        location(&self.home)
    }

    fn conversation(&self, id: &str) -> Result<String, String> {
        Ok(format!("{}/{SESSIONS}/{}.jsonl", self.home, safe(id)?))
    }

    fn title_path(&self, id: &str) -> Result<String, String> {
        Ok(format!("{}/{SESSIONS}/{}.title", self.home, safe(id)?))
    }

    pub fn spend(&self, id: &str, call: &Value) -> Result<(), String> {
        self.files
            .append(&self.usage_path(id)?, &(call.to_json() + "\n"))
    }

    pub fn spending(&self, id: &str) -> Vec<Value> {
        let Ok(path) = self.usage_path(id) else {
            return Vec::new();
        };
        let text = self.files.read(&path).unwrap_or_default();
        let lines = text.lines().filter(|line| !line.trim().is_empty());
        lines.filter_map(|line| json::parse(line).ok()).collect()
    }

    fn usage_path(&self, id: &str) -> Result<String, String> {
        Ok(format!("{}/{SESSIONS}/{}.usage", self.home, safe(id)?))
    }

    pub fn claim(&self, id: &str) -> Result<(), String> {
        let path = self.conversation(id)?;
        match self.files.exists(&path) {
            true => owned::claim(self.files, &path, owned::me()),
            false => Ok(()),
        }
    }

    pub fn append(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        self.append_as(id, messages, owned::me())
    }

    pub fn rewrite(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        self.rewrite_as(id, messages, owned::me())
    }

    fn append_as(&self, id: &str, messages: &[Message], who: &str) -> Result<(), String> {
        let path = self.conversation(id)?;
        owned::held(self.files, &path, id, who, || {
            self.files.append(&path, &lines(messages))
        })
    }

    fn rewrite_as(&self, id: &str, messages: &[Message], who: &str) -> Result<(), String> {
        let path = self.conversation(id)?;
        owned::held(self.files, &path, id, who, || match messages.is_empty() {
            true => self.files.remove(&path),
            false => self.files.write_private(&path, &lines(messages)),
        })
    }

    pub fn load(&self, id: &str) -> Result<Vec<Message>, String> {
        let text = self.files.read(&self.conversation(id)?)?;
        Ok(mended::kept(&text, renamed)?.messages)
    }

    pub fn mend(&self, id: &str) -> Result<(), String> {
        let path = self.conversation(id)?;
        if !self.files.exists(&path) {
            return Ok(());
        }
        let kept = mended::kept(&self.files.read(&path)?, |message| message)?;
        match kept.torn {
            true => self.rewrite(id, &kept.messages),
            false => Ok(()),
        }
    }

    pub fn name(&self, id: &str, title: &str) -> Result<(), String> {
        self.files.write(&self.title_path(id)?, title)
    }

    pub fn title(&self, id: &str) -> Option<String> {
        let path = self.title_path(id).ok()?;
        self.files
            .exists(&path)
            .then(|| self.files.read(&path).ok())?
    }

    pub fn conversations(&self) -> Vec<String> {
        let folder = format!("{}/{SESSIONS}", self.home);
        let entries = self.files.list(&folder).unwrap_or_default();
        let id_of = |path: &str| {
            let name = path.rsplit('/').next().unwrap_or(path);
            name.strip_suffix(".jsonl").map(str::to_string)
        };
        entries
            .iter()
            .filter_map(|entry| id_of(&entry.path))
            .collect()
    }
}

impl Store for JsonFiles<'_> {
    fn config(&self) -> Result<Option<Value>, String> {
        let path = self.config_path();
        if !self.files.exists(&path) {
            return Ok(None);
        }
        let parsed = json::parse(&self.files.read(&path)?);
        let value = parsed
            .map_err(|error| format!("{path} is not valid JSON ({error}); fix or delete it"))?;
        Ok(Some(value))
    }

    fn save_config(&self, config: &Value) -> Result<(), String> {
        let path = self.config_path();
        lock::locked(self.files, &path, || {
            self.files.write_private(&path, &config.to_json())
        })
    }

    fn location(&self) -> String {
        self.config_path()
    }
}

fn renamed(mut message: Message) -> Message {
    for block in &mut message.blocks {
        if let Block::ToolUse { name, .. } = block {
            *name = crate::tools::renamed::renamed(name).to_string();
        }
    }
    message
}

#[cfg(test)]
mod tests;
