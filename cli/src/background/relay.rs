use super::valid;
use crate::metrics::fields::{object, string, text};
use json::Value;
use sdk::front::Request;
use sdk::ports::Files;
use sdk::{Answer, Front, Question, Show};

pub struct Relay<'a> {
    pub files: &'a dyn Files,
    pub home: &'a str,
}

pub struct Asker<'a> {
    pub id: &'a str,
    pub label: &'a str,
}

fn answer_word(answer: Answer) -> &'static str {
    match answer {
        Answer::Yes => "yes",
        Answer::No => "no",
    }
}

pub fn answer_from(value: &Value) -> Answer {
    match text(value, "answer") {
        "yes" => Answer::Yes,
        _ => Answer::No,
    }
}

pub fn picked_from(value: &Value) -> Option<Vec<Vec<String>>> {
    let picked = value.get("picked")?.as_array()?;
    let labels = |answer: &Value| -> Vec<String> {
        let listed = answer.as_array().unwrap_or_default();
        listed
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    };
    Some(picked.iter().map(labels).collect())
}

pub fn approval(asker: &Asker, request: &Request) -> Value {
    let preview = request.preview.map_or(Value::Null, string);
    let reason = request.reason.map_or(Value::Null, string);
    object(vec![
        ("kind", string("approve")),
        ("agent", string(asker.id)),
        ("label", string(asker.label)),
        ("tool", string(request.tool)),
        ("args", request.args.clone()),
        ("preview", preview),
        ("reason", reason),
    ])
}

pub fn questions(asker: &Asker, questions: &[Question]) -> Value {
    let choice = |(label, hint): &(String, String)| {
        object(vec![("label", string(label)), ("hint", string(hint))])
    };
    let question = |question: &Question| {
        object(vec![
            ("header", string(question.header)),
            ("text", string(question.text)),
            (
                "choices",
                Value::Array(question.choices.iter().map(choice).collect()),
            ),
            ("multi", Value::Bool(question.multi)),
        ])
    };
    object(vec![
        ("kind", string("ask")),
        ("agent", string(asker.id)),
        ("label", string(asker.label)),
        (
            "questions",
            Value::Array(questions.iter().map(question).collect()),
        ),
    ])
}

fn choices_of(value: &Value) -> Vec<(String, String)> {
    let listed = value.get("choices").and_then(Value::as_array);
    let pair = |choice: &Value| {
        (
            text(choice, "label").to_string(),
            text(choice, "hint").to_string(),
        )
    };
    listed.unwrap_or_default().iter().map(pair).collect()
}

fn answered(ask: &Value, front: &dyn Front, task: &str) -> Option<Value> {
    front.show(&Show::Note(&format!(
        "The background agent {} ({}) asks:",
        text(ask, "agent"),
        text(ask, "label")
    )));
    match text(ask, "kind") {
        "approve" => {
            let preview = ask.get("preview").and_then(Value::as_str);
            let reason = ask.get("reason").and_then(Value::as_str);
            let args = ask.get("args").cloned().unwrap_or(Value::Null);
            let request = Request {
                tool: text(ask, "tool"),
                args: &args,
                preview,
                reason,
                from: Some(task),
            };
            let said = answer_word(front.approve(&request));
            Some(object(vec![("answer", string(said))]))
        }
        "ask" => Some(asked(ask, front)),
        _ => None,
    }
}

fn asked(ask: &Value, front: &dyn Front) -> Value {
    let listed = ask
        .get("questions")
        .and_then(Value::as_array)
        .unwrap_or_default();
    let choices: Vec<Vec<(String, String)>> = listed.iter().map(choices_of).collect();
    let questions: Vec<Question> = listed
        .iter()
        .zip(&choices)
        .map(|(each, choices)| Question {
            header: text(each, "header"),
            text: text(each, "text"),
            choices,
            multi: each.get("multi") == Some(&Value::Bool(true)),
        })
        .collect();
    let labels =
        |picked: &Vec<String>| Value::Array(picked.iter().map(|label| string(label)).collect());
    let picked = front
        .ask(&questions)
        .map(|answers| Value::Array(answers.iter().map(labels).collect()));
    object(vec![("picked", picked.unwrap_or(Value::Null))])
}

const NONCE: &str = "nonce";

pub fn sealed(value: Value, nonce: &str) -> Value {
    match value {
        Value::Object(mut fields) => {
            fields.retain(|(key, _)| key != NONCE);
            fields.push((NONCE.to_string(), string(nonce)));
            Value::Object(fields)
        }
        other => other,
    }
}

impl Relay<'_> {
    fn asks(&self, to: &str) -> String {
        format!("{}/agents/asks/{to}", self.home)
    }

    fn answer_path(&self, name: &str) -> String {
        format!("{}/agents/answers/{name}.json", self.home)
    }

    fn waiting_asks(&self, to: &str) -> Vec<String> {
        if !valid(to) {
            return Vec::new();
        }
        let entries = self.files.list(&self.asks(to)).unwrap_or_default();
        let wanted = entries
            .into_iter()
            .filter(|entry| !entry.folder && entry.path.ends_with(".json"));
        let mut paths: Vec<String> = wanted.map(|entry| entry.path).collect();
        paths.sort();
        paths
    }

    pub fn post(&self, to: &str, name: &str, ask: &Value) -> Result<(), String> {
        if !valid(to) || !valid(name) {
            return Err("the background agent's request has no valid name".to_string());
        }
        let path = format!("{}/{name}.json", self.asks(to));
        self.files.write(&path, &ask.to_json())
    }

    pub fn withdraw(&self, to: &str, name: &str) {
        let path = format!("{}/{name}.json", self.asks(to));
        if valid(to) && valid(name) && self.files.exists(&path) {
            let _ = self.files.remove(&path);
        }
    }

    pub fn answer(&self, name: &str, nonce: &str) -> Option<Value> {
        let path = self.answer_path(name);
        if !valid(name) || nonce.is_empty() || !self.files.exists(&path) {
            return None;
        }
        let read = self.files.read(&path).ok()?;
        let answer = json::parse(&read).ok()?;
        if text(&answer, NONCE) != nonce {
            return None;
        }
        let _ = self.files.remove(&path);
        Some(answer)
    }

    pub fn serve(&self, me: &str, front: &dyn Front) -> usize {
        let mut served = 0;
        for path in self.waiting_asks(me) {
            let read = self.files.read(&path);
            if self.files.remove(&path).is_err() {
                continue;
            }
            let name = path.rsplit('/').next().unwrap_or_default();
            let name = name.trim_end_matches(".json");
            let Some(ask) = read.ok().and_then(|read| json::parse(&read).ok()) else {
                continue;
            };
            let task = name.rsplit_once('-').map_or(name, |(task, _)| task);
            let Some(said) = answered(&ask, front, task) else {
                continue;
            };
            let said = sealed(said, text(&ask, NONCE));
            if valid(name)
                && self
                    .files
                    .write(&self.answer_path(name), &said.to_json())
                    .is_ok()
            {
                served += 1;
            }
        }
        served
    }
}
