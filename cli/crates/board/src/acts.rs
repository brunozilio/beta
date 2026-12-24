use crate::asks::pending;
use crate::assigning::PRIORITIES;
use crate::card::{COLUMNS, Card};
use crate::lanes::LANES;
use crate::moding::{FIELD, named};
use crate::people::Person;
use crate::routes::{Call, Refused, Told};
use crate::value::{cut, holds, list, said, text, whole};
use json::Value;
use std::sync::Arc;

pub type Noted = Arc<dyn Fn(&Person, &str, &[(&str, &str)]) + Send + Sync>;

const FORBIDDEN: u16 = 403;
const LONGEST: usize = 80;
const CHANGED: [&str; 5] = ["title", "model", "effort", "tiers", "priority"];
const PLAIN: [(&str, &str); 32] = [
    ("POST /api/server/update", "update start"),
    ("POST /api/server/update/now", "update hurry"),
    ("DELETE /api/server/update", "update cancel"),
    ("POST /api/github", "github connect"),
    ("POST /api/github/cancel", "cancel"),
    ("DELETE /api/github", "github disconnect"),
    ("PUT /api/github/author", "github author"),
    ("POST /api/github/clone", "github clone"),
    ("POST /api/mine/stop", "cancel"),
    ("PUT /api/permissions", "permissions change"),
    ("POST /api/folders/look", "folder look"),
    ("POST /api/folders/pick", "folder pick"),
    ("POST /api/console/stop", "cancel"),
    ("POST /api/cards/:id/stop", "cancel"),
    ("DELETE /api/console", "console clear"),
    ("POST /api/jira/sync", "jira sync"),
    ("PUT /api/jira/query", "jira query"),
    ("POST /api/projects", "project create"),
    ("PUT /api/projects/:id", "project change"),
    ("DELETE /api/projects/:id", "project remove"),
    ("DELETE /api/cards/:id", "task remove"),
    ("POST /api/cards/:id/start", "task start"),
    ("POST /api/cards/:id/front", "task front"),
    ("POST /api/cards/:id/deliver", "task deliver"),
    ("POST /api/cards/:id/fix", "task fix"),
    ("DELETE /api/cards/:id/job", "job stop"),
    ("POST /api/cards/:id/agent", "agent message"),
    ("DELETE /api/cards/:id/agent", "agent stop"),
    ("POST /api/cards/:id/drawing", "drawing pick"),
    ("POST /api/cards/:id/probe", "task check"),
    ("POST /api/cards/:id/owner", "task take over"),
    ("PUT /api/cards/:id/brief", "task brief"),
];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Act {
    pub did: &'static str,
    pub fields: Vec<(&'static str, String)>,
}

fn act(did: &'static str, fields: Vec<(&'static str, String)>) -> Act {
    Act { did, fields }
}

fn review(choice: &str) -> &'static str {
    match choice {
        "accept" | "auto" | "manual" | "bypass" => "plan accept",
        "keep" | "change" => "plan change",
        "dismiss" => "plan dismiss",
        "return" => "plan return",
        _ => "plan",
    }
}

fn answer(call: &Call, card: Option<&Card>) -> Act {
    let body = &call.body;
    let asked = whole(body, "asked");
    let ask = asked.and_then(|asked| pending(card?, Some(asked)));
    let Some(ask) = ask else {
        return act("answer", Vec::new());
    };
    let tool = || vec![("tool", text(ask, "tool").to_string())];
    match (text(ask, "ask"), text(body, "choice")) {
        ("permission", "yes") => act("approve", tool()),
        ("permission", "always") => act("always allow", tool()),
        ("permission", "rule") => act("rule add", tool()),
        ("permission", _) => act("deny", tool()),
        ("question", _) if body.get("dismiss") == Some(&json::Value::Bool(true)) => {
            act("dismiss", Vec::new())
        }
        ("question", _) => act("answer", Vec::new()),
        _ => act(review(text(body, "verdict")), Vec::new()),
    }
}

fn dialog(call: &Call, card: Option<&Card>) -> String {
    let asked = whole(&call.body, "asked");
    let items = card.map(Card::items).unwrap_or_default().iter();
    let mut dialogs = items.filter(|item| text(item, "kind") == "dialog");
    let found = dialogs.find(|item| asked.is_some() && whole(item, "asked") == asked);
    let shown = found.and_then(|item| item.get("dialog"));
    let title = shown.map_or("", |shown| match text(shown, "title") {
        "" => list(shown, "steps")
            .first()
            .map_or("", |step| text(step, "title")),
        title => title,
    });
    cut(title, LONGEST)
}

fn changed(body: &Value) -> Vec<(&'static str, String)> {
    let named = CHANGED.into_iter().filter(|name| body.get(name).is_some());
    let mut fields = vec![("changed", named.collect::<Vec<_>>().join(","))];
    let priority = PRIORITIES
        .into_iter()
        .find(|each| *each == text(body, "priority"));
    fields.extend(priority.map(|priority| ("priority", priority.to_string())));
    fields
}

fn moded(body: &Value) -> Vec<(&'static str, String)> {
    let mode = named(text(body, FIELD));
    let mode = mode.map(|mode| ("mode", mode.to_string()));
    mode.into_iter().collect()
}

fn limited(body: &Value) -> Vec<(&'static str, String)> {
    let lane = LANES.into_iter().find(|lane| *lane == text(body, "lane"));
    let limit = whole(body, "limit").unwrap_or(0).to_string();
    vec![("lane", lane.unwrap_or("").to_string()), ("limit", limit)]
}

fn server(call: &Call) -> Act {
    let on = holds(call.body.get("resume"));
    match call.route {
        "PUT /api/server/restart" => {
            let on = if on { "on" } else { "off" };
            act("resume change", vec![("resume", on.to_string())])
        }
        "PUT /api/server/queue" => match call.body.get("paused") {
            Some(Value::Bool(true)) => act("lanes pause", Vec::new()),
            _ => act("lanes resume", Vec::new()),
        },
        "PUT /api/server/version" => {
            let on = if holds(call.body.get("on")) {
                "on"
            } else {
                "off"
            };
            act("update change", vec![("update", on.to_string())])
        }
        _ => act("limit change", limited(&call.body)),
    }
}

fn access(call: &Call) -> Act {
    let body = &call.body;
    let person = ("person", cut(text(body, "name"), LONGEST));
    let role = ("as", cut(text(body, "role"), LONGEST));
    match (call.route, body.get("active")) {
        ("POST /api/people", _) => act("access add", vec![person, role]),
        (_, Some(Value::Bool(true))) => act("access on", vec![person]),
        (_, Some(_)) => act("access off", vec![person]),
        _ => act("access role", vec![person, role]),
    }
}

fn signing(body: &Value) -> Vec<(&'static str, String)> {
    let kind = ["none", "oidc", "saml"]
        .into_iter()
        .find(|kind| *kind == text(body, "kind"));
    let mut fields = vec![("kind", kind.unwrap_or("").to_string())];
    if let Some(Value::Bool(on)) = body.get("directory") {
        fields.push(("directory", if *on { "on" } else { "off" }.to_string()));
    }
    let secret = match body.get("secret") {
        Some(Value::String(_)) => "replaced",
        Some(Value::Null) => "removed",
        _ => "",
    };
    fields.push(("secret", secret.to_string()));
    fields
}

fn reviewed(call: &Call) -> Act {
    match holds(call.body.get("on")) {
        true => act("review finish", Vec::new()),
        false => act("review reopen", Vec::new()),
    }
}

fn told(call: &Call, card: Option<&Card>) -> Option<Act> {
    if let Some((_, did)) = PLAIN.iter().find(|(route, _)| *route == call.route) {
        return Some(act(did, Vec::new()));
    }
    Some(match call.route {
        "POST /api/console" | "POST /api/mine" | "POST /api/cards/:id/message" => {
            let words = said(call.body.get("text"));
            let (did, command) = toolbox::line::kind(&words);
            act(did, vec![("command", command.to_string())])
        }
        "POST /api/cards/:id/answer" => answer(call, card),
        "POST /api/console/dialog" | "POST /api/mine/dialog" | "POST /api/cards/:id/dialog" => {
            act("dialog", vec![("title", dialog(call, card))])
        }
        "POST /api/cards/:id/plan" => act(review(text(&call.body, "choice")), Vec::new()),
        "POST /api/cards/:id/move" => {
            let wanted = text(&call.body, "column");
            let column = COLUMNS.into_iter().find(|column| *column == wanted);
            act(
                "task move",
                vec![("column", column.unwrap_or("").to_string())],
            )
        }
        "POST /api/cards/:id/rewind" => act("task rewind", Vec::new()),
        "PATCH /api/cards/:id" => {
            let mut change = act("task change", changed(&call.body));
            let mode = moded(&call.body);
            if !mode.is_empty() && change.fields == [("changed", String::new())] {
                change = act("mode", Vec::new());
            }
            change.fields.extend(mode);
            change
        }
        "POST /api/cards" => act("task create", moded(&call.body)),
        route if route.starts_with("PUT /api/server") => server(call),
        "PUT /api/people" | "POST /api/people" => access(call),
        "POST /api/cards/:id/queued" => act("queue send", Vec::new()),
        "DELETE /api/cards/:id/queued" => act("queue remove", Vec::new()),
        "POST /api/cards/:id/merge" => {
            let method = crate::merging::method_of(&call.body).unwrap_or("");
            act("task merge", vec![("method", method.to_string())])
        }
        "POST /api/inbox/read" => act("inbox read", Vec::new()),
        "POST /api/inbox/snooze" => act("inbox snooze", Vec::new()),
        "PUT /api/profile" => act("profile name", Vec::new()),
        "PUT /api/profile/photo" => act("profile photo", Vec::new()),
        "DELETE /api/profile/photo" => act("profile photo remove", Vec::new()),
        "DELETE /api/rules" => act("rule remove", crate::trusting::named(&call.body)),
        "PUT /api/squad" => act(
            "squad switch",
            vec![("squad", text(&call.body, "id").to_string())],
        ),
        "PUT /api/profile/email" => act("profile email", Vec::new()),
        "PUT /api/company" => act("sign-in change", signing(&call.body)),
        "POST /api/company/token" => act("directory token", Vec::new()),
        "POST /api/company/test" => act("sign-in test", signing(&call.body)),
        route if crate::opinion::ROUTES.contains(&route) => crate::opinion::act(call)?,
        route if crate::threads::ROUTES.contains(&route) => crate::threads::act(call)?,
        crate::reviewing::ROUTE => reviewed(call),
        _ => return None,
    })
}

pub fn of(call: &Call, card: Option<&Card>) -> Option<Act> {
    let mut act = told(call, card)?;
    if let Some(card) = card {
        act.fields
            .push(("session", card.text("session").to_string()));
        act.fields
            .push(("project", card.text("project").to_string()));
    }
    let about = match call.route {
        route if route.contains("/projects/") => "project",
        _ => "task",
    };
    act.fields.push((about, call.id.to_string()));
    Some(act)
}

pub fn look() -> Act {
    act("look", Vec::new())
}

pub fn noted(noted: &Noted, person: &Person, mut act: Act, outcome: &Told) {
    let ending = match outcome {
        Ok(made) => {
            let about = match act.did {
                "task create" => Some("task"),
                "project create" => Some("project"),
                _ => None,
            };
            if let Some(about) = about {
                act.fields.push((about, text(made, "id").to_string()));
            }
            ""
        }
        Err(Refused(FORBIDDEN, _)) => " refused",
        Err(_) => " failed",
    };
    let fields: Vec<(&str, &str)> = act
        .fields
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    noted(person, &format!("{}{ending}", act.did), &fields);
}

#[cfg(test)]
mod tests;
