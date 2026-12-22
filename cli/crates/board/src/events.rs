use crate::card::{item, spoken};
use crate::exits::judge;
use crate::value::{holds, list, said, set, string, text, whole, within};
use json::Value;

const QUIET: &str = "Telemetry was not sent";
pub const PLANS: &str = ".agents/plans/";
pub const PAGES: &str = "\n\n---\n\n";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Folded {
    pub plan: Option<String>,
    pub plan_path: Option<String>,
    pub result: Option<String>,
    pub session: Option<String>,
    pub asked: Option<Value>,
    pub review: Option<Value>,
}

fn is(item: &Value, kind: &str, status: &str) -> bool {
    text(item, "kind") == kind && text(item, "status") == status
}

fn open<'a>(items: &'a mut [Value], kind: &str, event: &Value) -> Option<&'a mut Value> {
    let (id, name) = (text(event, "id"), event.get("name"));
    let named = |item: &Value| kind != "tool" || item.get("name") == name;
    let running = |item: &Value| is(item, kind, "running") && named(item);
    let own = |item: &Value| running(item) && (id.is_empty() || text(item, "call") == id);
    let bare = |item: &Value| running(item) && text(item, "call").is_empty();
    let own = items.iter().rposition(own);
    let at = own.or_else(|| items.iter().rposition(bare))?;
    items.get_mut(at)
}

fn settle(items: &mut [Value], status: &str) {
    for item in items {
        if is(item, "tool", "running") || is(item, "agent", "running") {
            set(item, "status", string(status));
        }
        if is(item, "ask", "pending") {
            set(item, "status", string("expired"));
        }
    }
}

fn shut(items: &mut [Value]) {
    for item in items
        .iter_mut()
        .filter(|each| is(each, "dialog", "pending"))
    {
        set(item, "status", string("closed"));
    }
}

pub fn pending_dialog(items: &[Value]) -> bool {
    items.iter().any(|item| is(item, "dialog", "pending"))
}

pub fn expire(items: &mut [Value]) {
    thought::settle(items);
    settle(items, "failed");
    shut(items);
}

fn given(event: &Value, name: &str, otherwise: Value) -> Value {
    let found = event.get(name).filter(|value| **value != Value::Null);
    found.cloned().unwrap_or(otherwise)
}

fn empty() -> Value {
    Value::Object(Vec::new())
}

fn number(event: &Value) -> Value {
    Value::Number(whole(event, "id").unwrap_or(0) as f64)
}

fn asked(items: &mut Vec<Value>, event: &Value, folded: &mut Folded) -> bool {
    let kind = text(event, "type");
    let mut fields = vec![
        ("ask", string(kind)),
        ("asked", number(event)),
        ("status", string("pending")),
    ];
    match kind {
        "permission" => fields.extend([
            ("tool", string(said(event.get("tool")))),
            ("input", given(event, "input", empty())),
            ("preview", given(event, "preview", Value::Null)),
            ("reason", given(event, "reason", Value::Null)),
            ("always", given(event, "always", Value::Null)),
        ]),
        "question" => {
            let questions = list(event, "questions").to_vec();
            fields.push(("questions", Value::Array(questions)));
        }
        _ => {
            let pages = list(event, "pages");
            let texts = pages.iter().map(|page| said(page.get("text")));
            folded.plan = Some(texts.collect::<Vec<_>>().join(PAGES));
            fields.push(("pages", Value::Array(pages.to_vec())));
        }
    }
    let made = item("ask", fields);
    folded.asked = Some(made.clone());
    items.push(made);
    true
}

fn streamed(items: &mut Vec<Value>, event: &Value) -> bool {
    let piece = said(event.get("text"));
    let last = items.last_mut().filter(|last| text(last, "kind") == "text");
    match last {
        Some(last) => {
            let whole = format!("{}{piece}", text(last, "text"));
            set(last, "text", string(whole));
        }
        None => items.push(spoken("text", &piece)),
    }
    true
}

fn begun(kind: &str, event: &Value, mut fields: Vec<(&str, Value)>) -> Value {
    fields.push(("call", string(text(event, "id"))));
    fields.push(("status", string("running")));
    item(kind, fields)
}

fn used(items: &mut Vec<Value>, event: &Value, folded: &mut Folded) -> bool {
    let input = given(event, "input", empty());
    let name = said(event.get("name"));
    let path = said(input.get("file_path"));
    if matches!(name.as_str(), "Write" | "Edit") && path.contains(PLANS) {
        folded.plan_path = Some(path);
    }
    let plan = text(&input, "plan");
    if name == "ExitPlanMode" && !plan.trim().is_empty() {
        folded.plan = Some(plan.to_string());
    }
    let fields = vec![("name", string(name)), ("input", input)];
    items.push(begun("tool", event, fields));
    true
}

fn ended(found: Option<&mut Value>, event: &Value) -> bool {
    let Some(found) = found else {
        return false;
    };
    let ok = holds(event.get("ok"));
    let fine = ok || text(found, "name") == "ExitPlanMode";
    set(found, "ok", Value::Bool(ok));
    set(found, "output", string(said(event.get("text"))));
    let status = if fine { "done" } else { "failed" };
    set(found, "status", string(status));
    judge(found);
    true
}

fn started(items: &mut Vec<Value>, event: &Value) -> bool {
    let agent = said(event.get("agent"));
    let label = match said(event.get("label")) {
        label if label.is_empty() => agent.clone(),
        label => label,
    };
    let fields = vec![("agent", string(agent)), ("label", string(label))];
    items.push(begun("agent", event, fields));
    true
}

fn finished(items: &mut Vec<Value>, event: &Value, folded: &mut Folded) -> bool {
    let result = said(event.get("text"));
    let session = said(event.get("session"));
    if !session.is_empty() {
        folded.session = Some(session);
    }
    settle(items, "done");
    let figure = |found: Option<&Value>| {
        let figure = found.and_then(Value::as_f64);
        Value::Number(figure.unwrap_or(0.0))
    };
    let cost = event.get("usage").and_then(|usage| usage.get("cost"));
    let fields = vec![
        ("text", string(result.clone())),
        ("cost", figure(cost)),
        ("duration", figure(event.get("duration_ms"))),
    ];
    items.push(item("result", fields));
    folded.result = Some(result);
    true
}

fn consoled(items: &mut Vec<Value>, event: &Value) -> bool {
    let words = said(event.get("text"));
    if words.trim().is_empty() {
        return false;
    }
    let tone = string(text(event, "type"));
    items.push(item(
        "console",
        vec![("text", string(words)), ("tone", tone)],
    ));
    true
}

fn withdrawn(items: &mut Vec<Value>) -> bool {
    let brief = |item: &Value| text(item, "kind") == "console" && text(item, "tone") == "brief";
    let Some(at) = items.iter().rposition(brief) else {
        return false;
    };
    items.remove(at);
    true
}

fn dialog(items: &mut Vec<Value>, event: &Value) -> bool {
    let fields = vec![
        ("asked", number(event)),
        ("dialog", event.clone()),
        ("status", string("pending")),
    ];
    items.push(item("dialog", fields));
    true
}

fn linked(items: &mut Vec<Value>, event: &Value) -> bool {
    let signing = |item: &&mut Value| {
        let dialog = item.get("dialog");
        is(item, "dialog", "pending") && dialog.is_some_and(|each| text(each, "kind") == "signing")
    };
    let (url, code) = (text(event, "url"), text(event, "code"));
    let found = items.iter_mut().rev().find(signing);
    let Some(dialog) = found.and_then(|item| within(item, "dialog")) else {
        items.push(spoken("note", format!("{url} {code}").trim()));
        return true;
    };
    set(dialog, "url", string(url));
    set(dialog, "code", string(code));
    true
}

fn closed(items: &mut [Value], event: &Value) -> bool {
    let wanted = whole(event, "id");
    let mut open = items
        .iter_mut()
        .filter(|item| is(item, "dialog", "pending"));
    let Some(found) = open.find(|item| whole(item, "asked") == wanted) else {
        return false;
    };
    set(found, "status", string("closed"));
    true
}

fn done(items: &mut Vec<Value>, event: &Value) -> bool {
    shut(items);
    let error = said(event.get("error"));
    if event.get("ok") == Some(&Value::Bool(false)) && !error.is_empty() {
        items.push(spoken("error", &error));
    }
    true
}

fn told(items: &mut Vec<Value>, kind: &str, words: &str) -> bool {
    if kind == "note" && words.starts_with(QUIET) {
        return false;
    }
    if kind == "error" {
        settle(items, "failed");
    }
    items.push(spoken(kind, words));
    true
}

pub fn fold(items: &mut Vec<Value>, event: &Value, folded: &mut Folded) -> bool {
    let kind = text(event, "type");
    let pondered = kind != "thinking" && thought::close(items);
    let changed = match kind {
        "thinking" => thought::thinking(items, event),
        "text" => streamed(items, event),
        "tool_use" => used(items, event, folded),
        "tool_result" => ended(open(items, "tool", event), event),
        "agent_start" => started(items, event),
        "agent_done" => ended(open(items, "agent", event), event),
        "permission" | "question" | "review" => asked(items, event, folded),
        "note" | "error" => told(items, kind, &said(event.get("text"))),
        "result" => finished(items, event, folded),
        "notice" | "print" | "brief" => consoled(items, event),
        "withdraw" => withdrawn(items),
        "clear" => told(items, "note", "Started a new conversation"),
        "dialog" => dialog(items, event),
        "dialog_closed" => closed(items, event),
        "link" => linked(items, event),
        "done" => done(items, event),
        _ => false,
    };
    pondered || changed
}

mod thought;

#[cfg(test)]
mod tests;
