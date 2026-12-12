mod vault;

use crate::tools::names;
use json::Value;
use sdk::ports::{Files, Store};
use sdk::transcript::{message_from, message_json};
use sdk::{Block, Message};

pub use vault::JsonVault;

const CONFIG: &str = "config.json";
const SESSIONS: &str = "sessions";

pub struct JsonFiles<'a> {
    pub files: &'a dyn Files,
    pub home: String,
}

fn safe(id: &str) -> Result<&str, String> {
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

impl JsonFiles<'_> {
    fn config_path(&self) -> String {
        format!("{}/{CONFIG}", self.home)
    }

    fn conversation(&self, id: &str) -> Result<String, String> {
        Ok(format!("{}/{SESSIONS}/{}.jsonl", self.home, safe(id)?))
    }

    fn title_path(&self, id: &str) -> Result<String, String> {
        Ok(format!("{}/{SESSIONS}/{}.title", self.home, safe(id)?))
    }

    fn usage_path(&self, id: &str) -> Result<String, String> {
        Ok(format!("{}/{SESSIONS}/{}.usage", self.home, safe(id)?))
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
        self.files.write(&self.config_path(), &config.to_json())
    }

    fn append(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        self.files.append(&self.conversation(id)?, &lines(messages))
    }

    fn rewrite(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        let path = self.conversation(id)?;
        if messages.is_empty() {
            return self.files.remove(&path);
        }
        self.files.write(&path, &lines(messages))
    }

    fn load(&self, id: &str) -> Result<Vec<Message>, String> {
        let text = self.files.read(&self.conversation(id)?)?;
        let lines = text.lines().filter(|line| !line.trim().is_empty());
        lines
            .map(|line| message_from(&json::parse(line)?).map(renamed))
            .collect()
    }

    fn name(&self, id: &str, title: &str) -> Result<(), String> {
        self.files.write(&self.title_path(id)?, title)
    }

    fn title(&self, id: &str) -> Option<String> {
        let path = self.title_path(id).ok()?;
        self.files
            .exists(&path)
            .then(|| self.files.read(&path).ok())?
    }

    fn conversations(&self) -> Vec<String> {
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

    fn spend(&self, id: &str, call: &Value) -> Result<(), String> {
        self.files
            .append(&self.usage_path(id)?, &(call.to_json() + "\n"))
    }

    fn spending(&self, id: &str) -> Vec<Value> {
        let Ok(path) = self.usage_path(id) else {
            return Vec::new();
        };
        let text = self.files.read(&path).unwrap_or_default();
        let lines = text.lines().filter(|line| !line.trim().is_empty());
        lines.filter_map(|line| json::parse(line).ok()).collect()
    }

    fn location(&self) -> String {
        self.config_path()
    }
}

fn renamed(mut message: Message) -> Message {
    for block in &mut message.blocks {
        if let Block::ToolUse { name, .. } = block {
            *name = names::current(name).to_string();
        }
    }
    message
}

#[cfg(test)]
mod tests {
    use super::JsonFiles;
    use sdk::ports::{Files, Store};
    use testkit::{Memory, said};

    fn store(files: &Memory) -> JsonFiles<'_> {
        JsonFiles {
            files,
            home: "/home".to_string(),
        }
    }

    #[test]
    fn a_conversation_saved_with_old_tool_names_comes_back_with_the_new_ones() {
        let files = Memory::default();
        let line = r#"{"role":"assistant","blocks":[{"type":"tool_use","id":"t1","name":"read_file","input":{"path":"a.rs"}}]}"#;
        files.write("/home/sessions/0002-b.jsonl", line).unwrap();
        let loaded = store(&files).load("0002-b").unwrap();
        let named = match &loaded[0].blocks[0] {
            sdk::Block::ToolUse { name, .. } => name.clone(),
            other => format!("{other:?}"),
        };
        assert_eq!(named, "Read");
    }

    #[test]
    fn conversations_are_lines_of_json_under_sessions_and_come_back_in_order() {
        let files = Memory::default();
        let store = store(&files);
        store.append("0001-a", &[said("first")]).unwrap();
        store.append("0001-a", &[said("second")]).unwrap();
        assert_eq!(store.load("0001-a").unwrap().len(), 2);
        assert_eq!(
            files
                .read("/home/sessions/0001-a.jsonl")
                .unwrap()
                .lines()
                .count(),
            2
        );
        store.name("0001-a", "Kiro sign-in").unwrap();
        assert_eq!(store.title("0001-a").as_deref(), Some("Kiro sign-in"));
        assert_eq!(store.conversations(), vec!["0001-a".to_string()]);
        store.rewrite("0001-a", &[]).unwrap();
        assert!(store.conversations().is_empty());
    }

    #[test]
    fn the_usage_of_each_call_is_a_line_of_json_beside_its_conversation() {
        let files = Memory::default();
        let store = store(&files);
        assert!(store.spending("0001-a").is_empty());
        let call = json::parse(r#"{"part":"main","input":12}"#).unwrap();
        store.spend("0001-a", &call).unwrap();
        store.spend("0001-a", &call).unwrap();
        files
            .append("/home/sessions/0001-a.usage", "{cut\n")
            .unwrap();
        assert_eq!(store.spending("0001-a"), vec![call.clone(), call.clone()]);
        assert!(store.conversations().is_empty());
        assert!(store.spend("../x", &call).is_err());
    }

    #[test]
    fn the_configuration_is_config_json_and_a_broken_one_says_which_file_to_fix() {
        let files = Memory::default();
        let store = store(&files);
        assert_eq!(store.config(), Ok(None));
        store
            .save_config(&json::parse(r#"{"model":"a:b"}"#).unwrap())
            .unwrap();
        assert!(files.read("/home/config.json").unwrap().contains("a:b"));
        files.write("/home/config.json", "{oops").unwrap();
        assert!(store.config().unwrap_err().contains("/home/config.json"));
    }

    #[test]
    fn an_id_that_could_leave_the_folder_is_refused() {
        let files = Memory::default();
        let store = store(&files);
        assert!(store.load("../config").is_err());
        assert!(store.append("a/b", &[]).is_err());
        assert!(store.name("", "t").is_err());
    }
}
