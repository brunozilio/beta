use json::Value;
use runtime::held;
use sdk::{Mark, Span, Tracer, Work};
use std::sync::{Arc, Mutex};
use wire::codec::get;

pub(crate) type Inbox = Arc<Mutex<Vec<Span>>>;

fn pairs(value: Option<&Value>) -> Vec<(String, Value)> {
    value
        .and_then(Value::as_object)
        .unwrap_or_default()
        .to_vec()
}

fn mark(value: &Value) -> Result<Mark, String> {
    Ok(Mark {
        at_ms: get::<f64>(value, "at_ms")? as i64,
        name: get(value, "name")?,
        attributes: pairs(value.get("attributes")),
    })
}

pub(crate) fn taken(value: &Value, conversation: &str) -> Result<Span, String> {
    let events = match value.get("events") {
        Some(Value::Array(each)) => each.iter().map(mark).collect::<Result<_, _>>()?,
        _ => Vec::new(),
    };
    let error: Option<String> = get(value, "error")?;
    Ok(Span {
        trace: get(value, "trace")?,
        id: get(value, "id")?,
        parent: get::<Option<String>>(value, "parent")?.unwrap_or_default(),
        conversation: conversation.to_string(),
        task: None,
        work: Work::Custom {
            name: get(value, "name")?,
            attributes: pairs(value.get("attributes")),
            events,
        },
        content: None,
        start_ms: get::<f64>(value, "start_ms")? as i64,
        end_ms: get::<f64>(value, "end_ms")? as i64,
        error,
    })
}

pub(crate) struct Gathered<'a> {
    pub(crate) tracer: &'a dyn Tracer,
    pub(crate) inbox: Inbox,
}

impl Tracer for Gathered<'_> {
    fn record(&self, span: Span) {
        self.tracer.record(span);
    }

    fn export(&self) -> Result<(), String> {
        let waiting = std::mem::take(&mut *held(&self.inbox));
        waiting
            .into_iter()
            .for_each(|span| self.tracer.record(span));
        self.tracer.export()
    }
}

#[cfg(test)]
mod tests;
