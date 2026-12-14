use json::Value;
use sdk::Show;
use sdk::front::Task;
use wire::codec::Fields;

fn typed(name: &str) -> Fields {
    Fields::new().with("type", &name.to_string())
}

fn said(text: &str) -> String {
    text.to_string()
}

fn tasks(tasks: &[(String, Task)]) -> Value {
    let state = |task: &Task| match task {
        Task::Pending => "pending",
        Task::Running => "running",
        Task::Finished => "finished",
    };
    let each = tasks.iter().map(|(name, task)| {
        Fields::new()
            .with("content", name)
            .with("status", &said(state(task)))
            .done()
    });
    Fields::new()
        .with("type", &said("custom"))
        .with("name", &said("tasks"))
        .value("data", Value::Array(each.collect()))
        .done()
}

pub(crate) fn event(show: &Show, window: u64) -> Value {
    match show {
        Show::Text(text) => typed("text").with("text", &said(text)),
        Show::Thinking(text) => typed("thinking").with("text", &said(text)),
        Show::Call {
            id,
            name,
            args,
            preview,
        } => typed("tool_call")
            .with("id", &said(id))
            .with("name", &said(name))
            .with("args", *args)
            .with("preview", &preview.map(said)),
        Show::Result {
            id,
            name,
            ok,
            text,
            preview,
        } => typed("tool_result")
            .with("id", &said(id))
            .with("name", &said(name))
            .with("ok", ok)
            .with("text", &said(text))
            .with("preview", &preview.map(said)),
        Show::Usage { input, output } => typed("usage")
            .with("input", input)
            .with("output", output)
            .with("window", &window),
        Show::Note(text) => typed("note").with("text", &said(text)),
        Show::Running(text) => typed("running").with("text", &said(text)),
        Show::Stage { skill, args } => typed("skill")
            .with("skill", &said(skill))
            .with("args", &said(args)),
        Show::Tasks(list) => return tasks(list),
        _ => return agent_event(show),
    }
    .done()
}

fn agent_event(show: &Show) -> Value {
    match show {
        Show::AgentStart {
            id,
            agent,
            label,
            args,
        } => typed("agent_start")
            .with("id", &said(id))
            .with("agent", &said(agent))
            .with("label", &said(label))
            .with("args", *args),
        Show::AgentStep {
            id,
            label,
            tool,
            step,
            tokens,
        } => typed("agent_step")
            .with("id", &said(id))
            .with("label", &said(label))
            .with("tool", &said(tool))
            .with("step", &said(step))
            .with("tokens", tokens),
        Show::AgentText { id, text } => typed("agent_text")
            .with("id", &said(id))
            .with("text", &said(text)),
        Show::AgentResult { id, ok, text } => typed("agent_result")
            .with("id", &said(id))
            .with("ok", ok)
            .with("text", &said(text)),
        Show::AgentDone {
            id,
            label,
            ok,
            text,
        } => typed("agent_done")
            .with("id", &said(id))
            .with("label", &said(label))
            .with("ok", ok)
            .with("text", &said(text)),
        _ => typed("note"),
    }
    .done()
}
