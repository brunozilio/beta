use crate::codec::{Fields, get};
use crate::peer::Peer;
use crate::provider::Lent;
use json::Value;
use sdk::ports::{Entry, Files, Job, Output, Progress, Shell, Vault};
use sdk::{Answer, Front, Question, Show};

pub struct Reach<'a> {
    pub(crate) lent: Lent<'a>,
}

impl<'a> Reach<'a> {
    pub fn new(peer: &'a Peer, within: u64) -> Reach<'a> {
        Reach {
            lent: Lent::new(peer, within),
        }
    }

    fn path(path: &str) -> Fields {
        Fields::new().with("path", &path.to_string())
    }
}

fn unwritten(path: &str) -> String {
    format!(
        "{path} cannot be changed: a plugin reads files through the program and never writes them; hand the change to the agent"
    )
}

fn entry(value: &Value) -> Result<Entry, String> {
    Ok(Entry {
        path: get(value, "path")?,
        folder: get(value, "folder")?,
    })
}

impl Files for Reach<'_> {
    fn read(&self, path: &str) -> Result<String, String> {
        self.lent.ask_for("files.read", Reach::path(path))
    }

    fn write(&self, path: &str, _text: &str) -> Result<(), String> {
        Err(unwritten(path))
    }

    fn append(&self, path: &str, _text: &str) -> Result<(), String> {
        Err(unwritten(path))
    }

    fn list(&self, folder: &str) -> Result<Vec<Entry>, String> {
        let params = Fields::new().with("folder", &folder.to_string());
        let listed: Vec<Value> = self.lent.ask_for("files.list", params)?;
        listed.iter().map(entry).collect()
    }

    fn exists(&self, path: &str) -> bool {
        self.lent
            .ask_for("files.exists", Reach::path(path))
            .unwrap_or(false)
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        Err(unwritten(path))
    }
}

fn question(question: &Question) -> Value {
    let choices: Vec<Vec<String>> = question
        .choices
        .iter()
        .map(|(label, about)| vec![label.clone(), about.clone()])
        .collect();
    Fields::new()
        .with("header", &question.header.to_string())
        .with("text", &question.text.to_string())
        .with("choices", &choices)
        .with("multi", &question.multi)
        .done()
}

impl Front for Reach<'_> {
    fn show(&self, _event: &Show) {}

    fn approve(&self, _request: &sdk::front::Request) -> Answer {
        Answer::No
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        let asked = Value::Array(questions.iter().map(question).collect());
        let params = Fields::new().value("questions", asked);
        let picked: Option<Vec<Vec<String>>> = self.lent.ask_for("front.ask", params).ok()?;
        picked
    }

    fn cancelled(&self) -> bool {
        false
    }

    fn attended(&self) -> bool {
        self.lent
            .ask_for("front.attended", Fields::new())
            .unwrap_or(false)
    }
}

const UNRUN: &str =
    "a plugin's tool runs no commands; hand the command to the agent, which runs it with Bash";

impl Shell for Reach<'_> {
    fn run_with(
        &self,
        _command: &str,
        _folder: &str,
        _timeout_ms: u64,
        _variables: &[(&str, &str)],
    ) -> Result<Output, String> {
        Err(UNRUN.to_string())
    }

    fn start(&self, _command: &str, _folder: &str) -> Result<String, String> {
        Err(UNRUN.to_string())
    }

    fn read(&self, _id: &str) -> Result<Progress, String> {
        Err(UNRUN.to_string())
    }

    fn stop(&self, _id: &str) -> Result<Progress, String> {
        Err(UNRUN.to_string())
    }

    fn log(&self, _id: &str) -> Result<String, String> {
        Err(UNRUN.to_string())
    }

    fn jobs(&self) -> Vec<Job> {
        Vec::new()
    }
}

impl Vault for Reach<'_> {
    fn get(&self, name: &str) -> Result<Option<Value>, String> {
        Err(format!("a plugin's tool reads no secret, {name} included"))
    }

    fn put(&self, name: &str, _value: Option<&Value>) -> Result<(), String> {
        Err(format!("a plugin's tool keeps no secret, {name} included"))
    }
}
