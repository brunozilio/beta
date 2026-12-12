use crate::codec::{object, string, text};
use crate::metrics::RECORD;
use crate::spend::{Call, call_from, call_json};
use json::Value;
use sdk::ports::Store;
use sdk::{Block, Message, Role};

const TITLE_LENGTH: usize = 60;
const PLACE: &str = "place";
const ROOT: &str = "root";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: String,
    pub title: String,
    pub touched: i64,
}

pub struct Log<'a> {
    pub store: &'a dyn Store,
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

fn checked(id: &str) -> Result<&str, String> {
    if valid(id) {
        Ok(id)
    } else {
        Err(format!(
            "`{id}` is not a session id; pick one from the list"
        ))
    }
}

impl Log<'_> {
    pub fn append(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        self.store.append(checked(id)?, messages)
    }

    pub fn rewrite(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        self.store.rewrite(checked(id)?, messages)
    }

    pub fn title(&self, id: &str, title: &str) -> Result<(), String> {
        self.store.name(checked(id)?, title)
    }

    pub fn heading(&self, id: &str, messages: &[Message]) -> String {
        self.named(id).unwrap_or_else(|| title(messages))
    }

    fn named(&self, id: &str) -> Option<String> {
        let text = self.store.title(id)?;
        let line = text.lines().next()?.trim().to_string();
        (!line.is_empty()).then_some(line)
    }

    pub fn spent(&self, id: &str, call: &Call) -> Result<(), String> {
        self.store.spend(checked(id)?, &call_json(call))
    }

    pub fn spending(&self, id: &str) -> Vec<Call> {
        let Ok(id) = checked(id) else {
            return Vec::new();
        };
        let lines = self.store.spending(id);
        let calls = lines.iter().filter(|line| line.get(RECORD).is_none());
        calls.map(call_from).collect()
    }

    pub fn note(&self, id: &str, record: &Value) -> Result<(), String> {
        self.store.spend(checked(id)?, record)
    }

    pub fn records(&self, id: &str) -> Vec<Value> {
        let Ok(id) = checked(id) else {
            return Vec::new();
        };
        let mut lines = self.store.spending(id);
        lines.retain(|line| line.get(RECORD).is_some());
        lines
    }

    pub fn place(&self, id: &str, root: &str) -> Result<(), String> {
        if self.placed(id).as_deref() == Some(root) {
            return Ok(());
        }
        self.note(
            id,
            &object(vec![(RECORD, string(PLACE)), (ROOT, string(root))]),
        )
    }

    pub fn placed(&self, id: &str) -> Option<String> {
        let records = self.records(id);
        let place = records
            .iter()
            .rev()
            .find(|record| text(record, RECORD) == PLACE)?;
        Some(text(place, ROOT).to_string())
    }

    pub fn load(&self, id: &str) -> Result<Vec<Message>, String> {
        self.store.load(checked(id)?)
    }

    pub fn list(&self, root: &str) -> Vec<Summary> {
        let mut ids: Vec<String> = self.store.conversations();
        ids.retain(|id| valid(id) && self.placed(id).as_deref() == Some(root));
        let summary = |id: String| {
            let messages = self.load(&id).ok()?;
            let title = self.heading(&id, &messages);
            let touched = self.touched(&id);
            Some(Summary { id, title, touched })
        };
        let mut listed: Vec<Summary> = ids.into_iter().filter_map(summary).collect();
        listed.sort_unstable_by(|a, b| (b.touched, &b.id).cmp(&(a.touched, &a.id)));
        listed
    }

    fn touched(&self, id: &str) -> i64 {
        let began = id.split('-').next().and_then(|ms| ms.parse().ok());
        let called = self.spending(id).iter().map(|call| call.at).max();
        began.into_iter().chain(called).max().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::Log;
    use testkit::{Shelf, said};

    #[test]
    fn messages_are_appended_and_come_back_in_order() {
        let shelf = Shelf::default();
        let log = Log { store: &shelf };
        log.append("0001-a", &[said("first question\nmore")])
            .unwrap();
        log.append("0001-a", &[said("second")]).unwrap();
        log.append("0002-b", &[said("newer")]).unwrap();
        log.place("0001-a", "/work").unwrap();
        log.place("0002-b", "/work").unwrap();
        assert_eq!(log.load("0001-a").unwrap().len(), 2);
        let listed = log.list("/work");
        assert_eq!(listed[0].id, "0002-b");
        assert_eq!(listed[1].title, "first question");
        log.title("0001-a", "Kiro sign-in\n").unwrap();
        assert_eq!(log.list("/work")[1].title, "Kiro sign-in");
        assert!(log.title("../x", "t").is_err());
    }

    #[test]
    fn the_conversation_used_last_comes_first_even_when_it_began_earlier() {
        let shelf = Shelf::default();
        let log = Log { store: &shelf };
        log.append("1000-old", &[said("resumed later")]).unwrap();
        log.append("2000-new", &[said("left alone")]).unwrap();
        let call = |at: i64| crate::spend::Call {
            part: "main".to_string(),
            model: "m".to_string(),
            at,
            took: 0,
            usage: sdk::Usage::default(),
            cost: None,
            task: None,
        };
        log.spent("1000-old", &call(3000)).unwrap();
        log.place("1000-old", "/work").unwrap();
        log.place("2000-new", "/work").unwrap();
        let listed = log.list("/work");
        assert_eq!(listed[0].id, "1000-old");
        assert_eq!(listed[0].touched, 3000);
        assert_eq!(listed[1].touched, 2000);
    }

    #[test]
    fn only_the_conversations_begun_in_the_folder_are_listed_there() {
        let shelf = Shelf::default();
        let log = Log { store: &shelf };
        log.append("0001-a", &[said("here")]).unwrap();
        log.append("0002-b", &[said("elsewhere")]).unwrap();
        log.append("0003-c", &[said("nowhere known")]).unwrap();
        log.place("0001-a", "/work").unwrap();
        log.place("0001-a", "/work").unwrap();
        log.place("0002-b", "/other").unwrap();
        let ids = |root: &str| {
            log.list(root)
                .into_iter()
                .map(|each| each.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids("/work"), vec!["0001-a".to_string()]);
        assert_eq!(ids("/other"), vec!["0002-b".to_string()]);
        assert_eq!(log.records("0001-a").len(), 1);
        assert!(log.spending("0001-a").is_empty());
    }

    #[test]
    fn records_beside_the_calls_are_kept_apart_from_them() {
        let shelf = Shelf::default();
        let log = Log { store: &shelf };
        let turn = crate::metrics::turn_json(&crate::metrics::Turn::default());
        log.note("0001-a", &turn).unwrap();
        assert!(log.spending("0001-a").is_empty());
        assert_eq!(log.records("0001-a"), vec![turn]);
        assert!(log.note("../x", &json::Value::Null).is_err());
    }

    #[test]
    fn an_id_that_could_leave_the_folder_is_refused() {
        let shelf = Shelf::default();
        let log = Log { store: &shelf };
        assert!(log.load("../config").is_err());
        assert!(log.append("a/b", &[]).is_err());
        assert!(log.load("").is_err());
    }
}
