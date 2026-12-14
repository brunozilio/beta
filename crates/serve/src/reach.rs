use crate::hooks::answer;
use json::Value;
use sdk::Message;
use sdk::hook::{Core, Event, Llm, Prefix};
use wire::codec::{Fields, Wire, get};
use wire::peer::{Answer, Fault};

fn text(params: &Value, name: &str) -> Result<String, Fault> {
    get::<String>(params, name).map_err(Fault::from)
}

fn maybe(params: &Value, name: &str) -> Option<String> {
    params.get(name).and_then(Value::as_str).map(str::to_string)
}

fn llm(core: &dyn Core, params: &Value) -> Answer {
    let label = text(params, "label")?;
    let messages: Vec<Message> = get(params, "messages").map_err(Fault::from)?;
    let (model, effort, system) = (
        maybe(params, "model"),
        maybe(params, "effort"),
        maybe(params, "system"),
    );
    let prefix = match maybe(params, "prefix").as_deref() {
        Some("main") => Prefix::Main,
        _ => Prefix::None,
    };
    let request = Llm {
        label: &label,
        shown: params.get("shown") == Some(&Value::Bool(true)),
        model: model.as_deref(),
        effort: effort.as_deref(),
        prefix,
        system: system.as_deref(),
        messages,
    };
    Ok(Value::String(core.llm(request)?))
}

fn tool(core: &dyn Core, params: &Value) -> Answer {
    let name = text(params, "name")?;
    let args = params.get("args").cloned().unwrap_or(Value::Null);
    let (ok, said) = match core.tool(&name, &args) {
        Ok(said) => (true, said),
        Err(said) => (false, said),
    };
    Ok(Fields::new().with("ok", &ok).with("text", &said).done())
}

fn fire(core: &dyn Core, params: &Value) -> Answer {
    let name = text(params, "event")?;
    let input = params.get("input").cloned().unwrap_or(Value::Null);
    let event = Event::Custom {
        name: &name,
        input: &input,
    };
    Ok(answer::json(&core.fire(&event)))
}

fn search(core: &dyn Core, params: &Value) -> Answer {
    let hits = core.search(&text(params, "query")?)?;
    let each = hits.iter().map(|hit| {
        Fields::new()
            .with("title", &hit.title)
            .with("url", &hit.url)
            .with("snippet", &hit.snippet)
            .done()
    });
    Ok(Value::Array(each.collect()))
}

fn threads(core: &dyn Core) -> Value {
    let each = core.threads().into_iter().map(|thread| {
        Fields::new()
            .with("id", &thread.id)
            .with("agent", &thread.agent)
            .with("label", &thread.label)
            .done()
    });
    Value::Array(each.collect())
}

fn set_task(core: &dyn Core, params: &Value) -> Answer {
    core.set_task(params.get("task").and_then(Value::as_str));
    Ok(Value::Null)
}

pub(crate) fn core(core: &dyn Core, method: &str, params: &Value) -> Answer {
    match method {
        "core.messages" => Ok(core.messages().put()),
        "core.skills" => Ok(core.skills().put()),
        "core.llm" => llm(core, params),
        "core.tool" => tool(core, params),
        "core.agent" => Ok(Value::String(
            core.agent(&text(params, "name")?, &text(params, "prompt")?)?,
        )),
        "core.fire" => fire(core, params),
        "core.searches" => Ok(Value::Bool(core.searches())),
        "core.search" => search(core, params),
        "core.threads" => Ok(threads(core)),
        "core.continue" => Ok(Value::String(
            core.tell(&text(params, "thread")?, &text(params, "message")?)?,
        )),
        "core.set_task" => set_task(core, params),
        other => Err(Fault::from(format!(
            "the engine answers no {other}; the core offers core.messages, core.skills, core.llm, core.tool, core.agent, core.fire, core.searches, core.search, core.threads, core.continue and core.set_task"
        ))),
    }
}

pub(crate) fn absent(method: &str, _params: &Value) -> Answer {
    Err(Fault::from(format!(
        "{method} is not offered to this call: the core is reached only from a tool run inside a turn"
    )))
}
