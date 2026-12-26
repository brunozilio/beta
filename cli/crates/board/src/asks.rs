use crate::card::Card;
use crate::moding::{ASK, EDIT, FREE};
use crate::prompts::revising;
use crate::replanning::Edited;
use crate::resuming::mode_of;
use crate::value::{list, object, said, string, text, whole};
use json::Value;

const EDITS: [&str; 4] = ["Edit", "Write", "NotebookEdit", "MultiEdit"];

type Reply = Vec<(&'static str, Value)>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub quote: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answered {
    pub reply: Reply,
    pub said: String,
    pub choice: String,
    pub mode: Option<&'static str>,
    pub allow_edits: bool,
    pub instead: Option<String>,
    pub comments: Vec<Comment>,
    pub tells: bool,
    pub lifts: bool,
    pub edited: Option<Edited>,
    pub words: Option<String>,
}

pub const GONE: &str = "that question was already answered or the agent stopped waiting for it";
const PERMISSION: &str = "permission";
pub const OTHER: &str = "the agent asks for something else now; read it and answer again";

pub fn pending(card: &Card, asked: Option<i64>) -> Option<&Value> {
    let waits = |item: &&Value| text(item, "kind") == "ask" && text(item, "status") == "pending";
    let mut waiting = card.items().iter().rev().filter(waits);
    waiting.find(|item| asked.is_none_or(|asked| whole(item, "asked") == Some(asked)))
}

pub fn meant<'a>(card: &'a Card, asked: i64, item: &str) -> Result<&'a Value, &'static str> {
    let same = |each: &&Value| text(each, "kind") == "ask" && whole(each, "asked") == Some(asked);
    let ask = pending(card, Some(asked)).ok_or(GONE)?;
    let fits = match item {
        "" => text(ask, "ask") != PERMISSION && card.items().iter().filter(same).count() == 1,
        item => text(ask, "id") == item,
    };
    fits.then_some(ask).ok_or(OTHER)
}

pub fn reserve(card: &mut Card, id: &str) -> bool {
    let waits = |item: &Value| text(item, "id") == id && text(item, "status") == "pending";
    card.items().iter().any(waits) && card.mark(id, "answered", None)
}

pub fn halted(card: &Card) -> bool {
    let waits = |item: &Value| text(item, "kind") == "ask" && text(item, "status") == "pending";
    let mut items = card.items().iter();
    items.any(|item| waits(item) && text(item, "ask") != "review")
}

pub fn allowed_already(card: &Card, ask: &Value) -> bool {
    text(ask, "ask") == "permission"
        && text(ask, "reason").is_empty()
        && (card.allows_edits() || [EDIT, FREE].contains(&mode_of(card)))
        && EDITS.contains(&text(ask, "tool"))
}

pub fn allowance(allow: bool) -> Reply {
    let kind = ("type", string("permission"));
    vec![kind, ("allow", Value::Bool(allow))]
}

fn always(scope: &str) -> Answered {
    let mut reply = allowance(true);
    reply.push(("always", Value::Bool(true)));
    Answered {
        reply,
        said: format!("Always allow {scope}"),
        ..Answered::default()
    }
}

fn permission(ask: &Value, body: &Value) -> Result<Answered, String> {
    let choice = text(body, "choice");
    allowed(ask, body).map(|given| Answered {
        choice: choice.to_string(),
        ..given
    })
}

fn allowed(ask: &Value, body: &Value) -> Result<Answered, String> {
    let edits = EDITS.contains(&text(ask, "tool"));
    let scope = text(ask, "always");
    let instead = said(body.get("text")).trim().to_string();
    let told = |allow: bool, words: &str| Answered {
        reply: allowance(allow),
        said: words.to_string(),
        ..Answered::default()
    };
    match text(body, "choice") {
        "yes" => Ok(told(true, "Yes")),
        "always" if edits => Ok(Answered {
            allow_edits: true,
            ..told(true, "Yes, allow all edits this session")
        }),
        "always" if !scope.is_empty() => Ok(always(scope)),
        "rule" if !scope.is_empty() => Ok(told(true, "Always accepted")),
        "instead" if !instead.is_empty() => Ok(Answered {
            instead: Some(instead),
            tells: true,
            ..told(false, "No, and told the agent what to do instead")
        }),
        "no" => Ok(told(false, "No")),
        _ => Err("choose yes, always, no or instead with a text".to_string()),
    }
}

fn picked(picks: &Value) -> Vec<String> {
    let one = std::slice::from_ref(picks);
    let picks = picks.as_array().unwrap_or(one).iter();
    let texts = picks.map(|pick| said(Some(pick)));
    texts.filter(|text| !text.is_empty()).collect()
}

fn answers(each: &[Vec<String>]) -> Reply {
    let strings = |picks: &Vec<String>| Value::Array(picks.iter().map(string).collect());
    let all = Value::Array(each.iter().map(strings).collect());
    vec![("type", string("answer")), ("answers", all)]
}

fn offered(question: &Value, picks: &[String]) -> bool {
    let choices = list(question, "choices");
    let labels: Vec<&str> = choices.iter().map(|choice| text(choice, "label")).collect();
    picks.iter().all(|pick| labels.contains(&pick.as_str()))
}

fn question(ask: &Value, body: &Value) -> Result<Answered, String> {
    let questions = list(ask, "questions");
    if body.get("dismiss") == Some(&Value::Bool(true)) {
        return Ok(Answered {
            reply: answers(&vec![Vec::new(); questions.len()]),
            said: "Dismissed without an answer".to_string(),
            ..Answered::default()
        });
    }
    let given = list(body, "answers");
    if given.len() != questions.len() {
        return Err(format!("answer each of the {} questions", questions.len()));
    }
    let given: Vec<Vec<String>> = given.iter().map(picked).collect();
    let line = |(question, picks): (&Value, &Vec<String>)| {
        let name = match text(question, "header") {
            "" => text(question, "text"),
            header => header,
        };
        let picks = match picks.is_empty() {
            true => "no answer".to_string(),
            false => picks.join(", "),
        };
        format!("{name}: {picks}")
    };
    let lines: Vec<String> = questions.iter().zip(&given).map(line).collect();
    let mut each = questions.iter().zip(&given);
    Ok(Answered {
        reply: answers(&given),
        said: lines.join("\n"),
        tells: !each.all(|(question, picks)| offered(question, picks)),
        ..Answered::default()
    })
}

fn verdict(given: &str, words: &str, mode: Option<&'static str>) -> Answered {
    Answered {
        reply: vec![("type", string("review")), ("verdict", string(given))],
        said: words.to_string(),
        mode,
        ..Answered::default()
    }
}

pub fn quoted(comments: &[Comment], words: &str) -> String {
    let each = |comment: &Comment| format!("On \"{}\": {}", comment.quote, comment.text);
    let mut parts: Vec<String> = comments.iter().map(each).collect();
    parts.push(words.to_string());
    parts.retain(|part| !part.is_empty());
    parts.join("\n\n")
}

fn review(body: &Value) -> Result<Answered, String> {
    let given = text(body, "verdict");
    let manual = "Yes, and manually approve edits";
    match given {
        "dismiss" => return Ok(verdict("dismissed", "Dismissed", None)),
        "accept" => return Ok(verdict("manual", "Approved", Some(EDIT))),
        "bypass" => {
            let mut answered = verdict("bypass", "Yes, and use auto mode", Some(FREE));
            answered.lifts = true;
            return Ok(answered);
        }
        "manual" => return Ok(verdict("manual", manual, Some(ASK))),
        _ => {}
    }
    let comments = comments_of(body.get("comments"));
    let words = said(body.get("text")).trim().to_string();
    let whole = quoted(&comments, &words);
    if given != "change" || whole.is_empty() {
        return Err("choose bypass, manual or change with what to change".to_string());
    }
    let told = match words.is_empty() {
        true => "Stayed in plan mode",
        false => &words,
    };
    let mut answered = verdict("change", told, None);
    answered.reply.push(("text", string(whole)));
    answered.comments = comments;
    answered.tells = true;
    Ok(answered)
}

pub fn accepted(ask: &Value, edited: Option<Edited>) -> Result<Answered, String> {
    let mut given = answered(ask, &object(vec![("verdict", string("accept"))]))?;
    if let Some(edited) = &edited {
        given.reply.push(("plan", string(&edited.plan)));
    }
    given.tells = edited.is_some();
    given.edited = edited;
    Ok(given)
}

pub fn changing(
    ask: &Value,
    (words, comments): (&str, &[Comment]),
    edited: Option<Edited>,
) -> Result<Answered, String> {
    let body = vec![
        ("verdict", string("change")),
        ("text", string(words)),
        ("comments", listed(comments)),
    ];
    let mut given = answered(ask, &object(body))?;
    for (_, told) in given.reply.iter_mut().filter(|(name, _)| *name == "text") {
        *told = string(revising(
            told.as_str().unwrap_or(""),
            edited.as_ref().map(|edited| edited.plan.as_str()),
        ));
    }
    given.edited = edited;
    Ok(given)
}

pub fn comments_of(given: Option<&Value>) -> Vec<Comment> {
    let given = given.and_then(Value::as_array).unwrap_or_default();
    let part = |each: &Value, name: &str| said(each.get(name)).trim().to_string();
    let each = |each: &Value| Comment {
        quote: part(each, "quote"),
        text: part(each, "text"),
    };
    let read = given.iter().map(each);
    read.filter(|comment| !comment.quote.is_empty() && !comment.text.is_empty())
        .collect()
}

pub fn listed(comments: &[Comment]) -> Value {
    let each = |comment: &Comment| {
        object(vec![
            ("quote", string(&comment.quote)),
            ("text", string(&comment.text)),
        ])
    };
    Value::Array(comments.iter().map(each).collect())
}

pub fn answered(ask: &Value, body: &Value) -> Result<Answered, String> {
    match text(ask, "ask") {
        "permission" => permission(ask, body),
        "question" => question(ask, body),
        _ => review(body),
    }
}

#[cfg(test)]
mod tests;
