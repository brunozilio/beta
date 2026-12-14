use json::Value;
use sdk::Message;
use sdk::hook::{HookResult, Replace, Update, Work};
use wire::codec::{Fields, get};

fn text(value: &Value, name: &str) -> Option<String> {
    value.get(name).and_then(Value::as_str).map(str::to_string)
}

fn replace(value: &Value) -> Result<Replace, String> {
    let from: u64 = get(value, "from")?;
    let to: Option<u64> = get(value, "to")?;
    let with: Vec<Message> = get(value, "with")?;
    let index =
        |number: u64| usize::try_from(number).map_err(|_| "messages: too large".to_string());
    Ok(Replace {
        from: index(from)?,
        to: to.map(index).transpose()?,
        with,
    })
}

fn work(value: &Value) -> Result<Work, String> {
    let wanted =
        |name: &str| text(value, name).ok_or_else(|| format!("run: a work item needs its {name}"));
    match value.get("kind").and_then(Value::as_str) {
        Some("message") => Ok(Work::Message(wanted("text")?)),
        Some("tool") => Ok(Work::Tool {
            tool: wanted("tool")?,
            args: value.get("args").cloned().unwrap_or(Value::Null),
        }),
        Some("agent") => Ok(Work::Agent {
            agent: wanted("agent")?,
            prompt: wanted("prompt")?,
        }),
        _ => Err("run: each work item is a message, a tool or an agent".to_string()),
    }
}

fn groups(value: &Value) -> Result<Update, String> {
    let lists: Vec<Vec<u64>> = get(value, "groups")?;
    let index = |number: u64| usize::try_from(number).map_err(|_| "groups: too large".to_string());
    let groups = lists
        .into_iter()
        .map(|group| group.into_iter().map(index).collect())
        .collect::<Result<_, _>>()?;
    Ok(Update::Groups(groups))
}

fn request(value: &Value) -> Result<Update, String> {
    Ok(Update::Request {
        system: text(value, "system"),
        messages: get(value, "messages")?,
    })
}

fn prompt(value: &Value) -> Option<String> {
    let prompt = value.get("prompt")?;
    prompt
        .as_str()
        .map(str::to_string)
        .or_else(|| text(prompt, "text"))
}

pub(crate) fn update(event: &str, value: &Value) -> Result<Option<Update>, String> {
    let some = |found: Option<String>, make: fn(String) -> Update| Ok(found.map(make));
    match event {
        "SystemPrompt" => some(text(value, "system"), Update::System),
        "UserPromptSubmit" => some(prompt(value), Update::Prompt),
        "SubagentStart" => match (text(value, "root"), text(value, "report")) {
            (Some(root), _) => Ok(Some(Update::Root(root))),
            (None, Some(report)) => Ok(Some(Update::Report(report))),
            (None, None) => some(prompt(value), Update::Task),
        },
        "SubagentStop" => some(text(value, "report"), Update::Report),
        "ModelRequest" => request(value).map(Some),
        "ModelStream" => match text(value, "shown") {
            Some(shown) => Ok(Some(Update::Shown(shown))),
            None => some(text(value, "text"), Update::Text),
        },
        "PostToolUse" => some(text(value, "text"), Update::Text),
        "PreToolUse" => Ok(value.get("args").cloned().map(Update::Args)),
        "PreToolBatch" => groups(value).map(Some),
        _ => Ok(None),
    }
}

pub(crate) fn result(event: &str, value: &Value) -> Result<HookResult, String> {
    if *value == Value::Null {
        return Ok(HookResult::default());
    }
    let run = match value.get("run").and_then(Value::as_array) {
        Some(items) => items.iter().map(work).collect::<Result<_, _>>()?,
        None => Vec::new(),
    };
    let messages = match value.get("messages") {
        Some(Value::Null) | None => None,
        Some(given) => Some(replace(given)?),
    };
    let update = match value.get("update") {
        Some(Value::Null) | None => None,
        Some(given) => update(event, given)?,
    };
    Ok(HookResult {
        context: text(value, "context"),
        show: text(value, "show"),
        block: text(value, "block"),
        confirm: text(value, "confirm"),
        allow: value.get("allow") == Some(&Value::Bool(true)),
        messages,
        run,
        update,
    })
}

fn update_json(update: &Update) -> Value {
    let one = |name: &str, given: &str| Fields::new().with(name, &given.to_string()).done();
    match update {
        Update::System(system) => one("system", system),
        Update::Prompt(prompt) => Fields::new().value("prompt", one("text", prompt)).done(),
        Update::Task(task) => one("prompt", task),
        Update::Root(root) => one("root", root),
        Update::Report(report) => one("report", report),
        Update::Text(given) => one("text", given),
        Update::Shown(given) => one("shown", given),
        Update::Args(args) => Fields::new().with("args", args).done(),
        Update::Request { system, messages } => Fields::new()
            .with("system", system)
            .with("messages", messages)
            .done(),
        Update::Groups(groups) => {
            let groups: Vec<Vec<u64>> = groups
                .iter()
                .map(|group| group.iter().map(|at| *at as u64).collect())
                .collect();
            Fields::new().with("groups", &groups).done()
        }
    }
}

fn work_json(work: &Work) -> Value {
    let kind = |name: &str| Fields::new().with("kind", &name.to_string());
    match work {
        Work::Message(text) => kind("message").with("text", text),
        Work::Tool { tool, args } => kind("tool").with("tool", tool).with("args", args),
        Work::Agent { agent, prompt } => kind("agent").with("agent", agent).with("prompt", prompt),
    }
    .done()
}

pub(crate) fn json(result: &HookResult) -> Value {
    let mut fields = Fields::new()
        .with("context", &result.context)
        .with("show", &result.show)
        .with("block", &result.block)
        .with("confirm", &result.confirm)
        .with("allow", &result.allow)
        .value(
            "run",
            Value::Array(result.run.iter().map(work_json).collect()),
        );
    if let Some(replace) = &result.messages {
        let to = replace.to.map(|to| to as u64);
        let replaced = Fields::new()
            .with("from", &(replace.from as u64))
            .with("to", &to)
            .with("with", &replace.with);
        fields = fields.value("messages", replaced.done());
    }
    if let Some(update) = &result.update {
        fields = fields.value("update", update_json(update));
    }
    fields.done()
}

#[cfg(test)]
mod tests;
