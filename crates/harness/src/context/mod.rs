mod repair;
mod text;

pub use repair::repair;
pub use text::{hash, parse, render};

use crate::log::valid;
use sdk::ports::Files;
use sdk::{Message, Role};

const SESSIONS: &str = "sessions";
const CURRENT: &str = "context.json";
const GOOD: &str = "context.good.json";

#[derive(Debug, Default)]
pub struct Tracked {
    pub hash: Option<u64>,
    pub count: usize,
    pub edits: u64,
    pub before: Option<Vec<Message>>,
}

pub struct ContextFile<'a> {
    pub files: &'a dyn Files,
    pub home: &'a str,
}

fn checked(id: &str) -> Result<&str, String> {
    match valid(id) {
        true => Ok(id),
        false => Err(format!(
            "`{id}` is not a session id; the context file needs one"
        )),
    }
}

impl ContextFile<'_> {
    fn folder(&self) -> String {
        format!("{}/{SESSIONS}", self.home)
    }

    fn named(&self, id: &str, ending: &str) -> Result<String, String> {
        Ok(format!("{}/{}.{ending}", self.folder(), checked(id)?))
    }

    pub fn path(&self, id: &str) -> Result<String, String> {
        self.named(id, CURRENT)
    }

    pub fn granted(&self, id: &str) -> Option<String> {
        let folder = self.files.real(&self.folder());
        valid(id).then(|| format!("{folder}/{id}.{CURRENT}"))
    }

    pub fn read(&self, id: &str) -> Option<String> {
        let path = self.path(id).ok()?;
        self.files
            .exists(&path)
            .then(|| self.files.read(&path).ok())?
    }

    pub fn write(&self, id: &str, messages: &[Message]) -> Result<u64, String> {
        let text = render(messages);
        self.files.write(&self.path(id)?, &text)?;
        Ok(hash(&text))
    }

    pub fn keep_good(&self, id: &str) -> Result<(), String> {
        let text = self.files.read(&self.path(id)?)?;
        self.files.write(&self.named(id, GOOD)?, &text)
    }

    pub fn load(&self, id: &str) -> Option<Vec<Message>> {
        let readable = |ending: &str| {
            let path = self.named(id, ending).ok()?;
            let text = self.files.read(&path).ok()?;
            let messages = repair(parse(&text).ok()?);
            (!messages.is_empty()).then_some(messages)
        };
        readable(CURRENT).or_else(|| readable(GOOD))
    }

    pub fn mirror(
        &self,
        id: &str,
        messages: &[Message],
        tracked: &mut Tracked,
    ) -> Result<(), String> {
        tracked.hash = Some(self.write(id, messages)?);
        tracked.count = messages.len();
        Ok(())
    }

    pub fn edited(&self, id: &str, tracked: &Tracked) -> Option<String> {
        let text = self.read(id)?;
        (tracked.hash != Some(hash(&text))).then_some(text)
    }
}

pub fn adopt(text: &str, messages: &[Message], count: usize) -> Result<Vec<Message>, String> {
    let mut whole = parse(text)?;
    whole.extend_from_slice(&messages[count.min(messages.len())..]);
    let adopted = repair(whole);
    match adopted.last() {
        Some(last) if last.role == Role::User => Ok(adopted),
        Some(_) => Err("it does not end with a message of the person or a tool result".to_string()),
        None => Err("it holds no message once unpaired calls and results are dropped".to_string()),
    }
}

#[cfg(test)]
mod tests;
