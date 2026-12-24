use super::front::{Printer, object, text};
use super::inbox::Inbox;
use builtin::tools::review::{self, Verdict};
use json::Value;
use sdk::front::Request;
use sdk::{Answer, Question};
use std::io::Write;

pub trait Said {
    fn say(&self, event: Value);
    fn number(&self) -> u64;
    fn moved(&self, mode: &str);
    fn remember(&self, _tool: &str) {}
}

fn id(number: u64) -> Value {
    Value::Number(number as f64)
}

fn optional(value: Option<&str>) -> Value {
    value.map_or(Value::Null, text)
}

fn scope(request: &Request) -> Option<String> {
    let asks = request.reason.is_none() && request.from.is_none();
    asks.then(|| builtin::modes::scope(request.tool, request.args))?
}

pub fn permission(number: u64, request: &Request) -> Value {
    object(vec![
        ("type", text("permission")),
        ("id", id(number)),
        ("tool", text(request.tool)),
        ("input", request.args.clone()),
        ("preview", optional(request.preview)),
        ("reason", optional(request.reason)),
        ("from", optional(request.from)),
        ("always", optional(scope(request).as_deref())),
    ])
}

pub fn approve(said: &dyn Said, inbox: &Inbox, request: &Request) -> Answer {
    let number = said.number();
    said.say(permission(number, request));
    let reply = inbox.reply(number).unwrap_or(Value::Null);
    let flag = |name: &str| reply.get(name) == Some(&Value::Bool(true));
    if !flag("allow") {
        return Answer::No;
    }
    if flag("always") && scope(request).is_some() {
        said.remember(request.tool);
    }
    Answer::Yes
}

fn question(asked: &Question) -> Value {
    let choices = asked.choices.iter().map(|(label, description)| {
        object(vec![
            ("label", text(label)),
            ("description", text(description)),
        ])
    });
    object(vec![
        ("header", text(asked.header)),
        ("text", text(asked.text)),
        ("choices", Value::Array(choices.collect())),
        ("multi", Value::Bool(asked.multi)),
    ])
}

pub fn picks(reply: &Value) -> Option<Vec<Vec<String>>> {
    let each = |answer: &Value| {
        let picked = answer.as_array().unwrap_or_default().iter();
        picked
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    };
    let answers = reply.get("answers")?.as_array()?;
    Some(answers.iter().map(each).collect())
}

pub fn verdict(reply: &Value) -> Verdict {
    let told = reply.get("text").and_then(Value::as_str).unwrap_or("");
    match reply.get("verdict").and_then(Value::as_str) {
        Some("bypass") => Verdict::Bypass,
        Some("manual") => Verdict::Manual,
        Some("change") if !told.trim().is_empty() => Verdict::Change(told.trim().to_string()),
        _ => Verdict::Dismissed,
    }
}

fn judged(reply: &Value) -> Verdict {
    let plan = reply.get("plan").and_then(Value::as_str).unwrap_or("");
    match verdict(reply) {
        Verdict::Manual if !plan.trim().is_empty() => Verdict::Edited(plan.trim().to_string()),
        verdict => verdict,
    }
}

pub fn review_of(number: u64, pages: &[(String, String)]) -> Value {
    let shown = pages
        .iter()
        .map(|(name, plan)| object(vec![("name", text(name)), ("text", text(plan))]));
    object(vec![
        ("type", text("review")),
        ("id", id(number)),
        ("pages", Value::Array(shown.collect())),
    ])
}

pub fn questions_of(number: u64, (tool, questions): (Option<&str>, &[Question])) -> Value {
    object(vec![
        ("type", text("question")),
        ("id", id(number)),
        ("tool", optional(tool)),
        (
            "questions",
            Value::Array(questions.iter().map(question).collect()),
        ),
    ])
}

fn reviewed(said: &dyn Said, inbox: &Inbox, pages: &[(String, String)]) -> Verdict {
    let number = said.number();
    said.say(review_of(number, pages));
    let reply = inbox.reply(number).unwrap_or(Value::Null);
    let mode = reply.get("mode").and_then(Value::as_str);
    let verdict = judged(&reply);
    match verdict {
        Verdict::Bypass => said.moved("bypass"),
        Verdict::Manual | Verdict::Edited(_) => said.moved(mode.unwrap_or("default")),
        Verdict::Change(_) | Verdict::Dismissed => {}
    }
    verdict
}

pub fn ask(
    said: &dyn Said,
    inbox: &Inbox,
    (tool, questions): (Option<&str>, &[Question]),
) -> Option<Vec<Vec<String>>> {
    if let Some(pages) = review::pages(questions) {
        return review::answer(&reviewed(said, inbox, &pages));
    }
    let number = said.number();
    said.say(questions_of(number, (tool, questions)));
    inbox.reply(number).and_then(|reply| picks(&reply))
}

impl<W: Write + Send> Printer<W> {
    pub(super) fn asks(&self, asked: (Option<&str>, &[Question])) -> Option<Vec<Vec<String>>> {
        let answer = ask(self, self.inbox()?, asked);
        if let Some(trail) = self.trail() {
            trail.answered(asked.1, answer.as_ref());
        }
        answer
    }
}

#[cfg(test)]
mod tests;
