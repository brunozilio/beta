use crate::codec::{message_from, message_json};
use sdk::ports::Files;
use sdk::{Block, Message, Role};

const TITLE_LENGTH: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: String,
    pub title: String,
}

pub struct Log<'a> {
    pub files: &'a dyn Files,
    pub folder: String,
}

pub(crate) fn valid(id: &str) -> bool {
    let allowed = |letter: char| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_';
    !id.is_empty() && id.chars().all(allowed)
}

fn title(messages: &[Message]) -> String {
    let said = |message: &Message| match message.blocks.first() {
        Some(Block::Text(text)) if message.role == Role::User => Some(text.clone()),
        _ => None,
    };
    let first = messages.iter().find_map(said).unwrap_or_default();
    let line = first.lines().next().unwrap_or_default();
    line.chars().take(TITLE_LENGTH).collect()
}

impl Log<'_> {
    fn path(&self, id: &str) -> Result<String, String> {
        if !valid(id) {
            return Err(format!(
                "`{id}` is not a session id; pick one from the list"
            ));
        }
        Ok(format!("{}/{id}.jsonl", self.folder))
    }

    pub fn append(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        let lines = messages
            .iter()
            .map(|message| message_json(message).to_json() + "\n");
        self.files
            .append(&self.path(id)?, &lines.collect::<String>())
    }

    pub fn rewrite(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        let path = self.path(id)?;
        if messages.is_empty() {
            return self.files.remove(&path);
        }
        let lines = messages
            .iter()
            .map(|message| message_json(message).to_json() + "\n");
        self.files.write(&path, &lines.collect::<String>())
    }

    pub fn title(&self, id: &str, title: &str) -> Result<(), String> {
        self.path(id)?;
        self.files
            .write(&format!("{}/{id}.title", self.folder), title)
    }

    fn named(&self, id: &str) -> Option<String> {
        let path = format!("{}/{id}.title", self.folder);
        let text = self
            .files
            .exists(&path)
            .then(|| self.files.read(&path).ok())??;
        let line = text.lines().next()?.trim().to_string();
        (!line.is_empty()).then_some(line)
    }

    pub fn load(&self, id: &str) -> Result<Vec<Message>, String> {
        let text = self.files.read(&self.path(id)?)?;
        let lines = text.lines().filter(|line| !line.trim().is_empty());
        lines
            .map(|line| message_from(&json::parse(line)?))
            .collect()
    }

    pub fn list(&self) -> Vec<Summary> {
        let entries = self.files.list(&self.folder).unwrap_or_default();
        let id_of = |path: &str| {
            let name = path.rsplit('/').next().unwrap_or(path);
            name.strip_suffix(".jsonl").map(str::to_string)
        };
        let mut ids: Vec<String> = entries
            .iter()
            .filter_map(|entry| id_of(&entry.path))
            .collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        let summary = |id: String| {
            let messages = self.load(&id).ok()?;
            let title = self.named(&id).unwrap_or_else(|| title(&messages));
            Some(Summary { id, title })
        };
        ids.into_iter().filter_map(summary).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Log;
    use testkit::{Memory, said};

    #[test]
    fn messages_are_appended_and_come_back_in_order() {
        let files = Memory::default();
        let log = Log {
            files: &files,
            folder: "/home/sessions".to_string(),
        };
        log.append("0001-a", &[said("first question\nmore")])
            .unwrap();
        log.append("0001-a", &[said("second")]).unwrap();
        log.append("0002-b", &[said("newer")]).unwrap();
        assert_eq!(log.load("0001-a").unwrap().len(), 2);
        let listed = log.list();
        assert_eq!(listed[0].id, "0002-b");
        assert_eq!(listed[1].title, "first question");
        log.title("0001-a", "Kiro sign-in\n").unwrap();
        assert_eq!(log.list()[1].title, "Kiro sign-in");
        assert!(log.title("../x", "t").is_err());
    }

    #[test]
    fn an_id_that_could_leave_the_folder_is_refused() {
        let files = Memory::default();
        let log = Log {
            files: &files,
            folder: "/home/sessions".to_string(),
        };
        assert!(log.load("../config").is_err());
        assert!(log.append("a/b", &[]).is_err());
        assert!(log.load("").is_err());
    }
}
