use json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum Work {
    Run {
        call: String,
        outcome: String,
    },
    Step {
        node: String,
        visit: u32,
        attempt: u32,
        key: String,
        outcome: String,
    },
    Custom {
        name: String,
        attributes: Vec<(String, Value)>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub at_ms: i64,
    pub name: String,
    pub attributes: Vec<(String, Value)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub trace: String,
    pub id: String,
    pub parent: String,
    pub run: String,
    pub workflow: String,
    pub version: u32,
    pub work: Work,
    pub marks: Vec<Mark>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub error: Option<String>,
}

pub trait Tracer: Send + Sync {
    fn record(&self, span: Span);

    fn export(&self) -> Result<(), String>;
}

#[derive(Clone, Copy, Default)]
pub struct SpanRef<'a> {
    pub trace: &'a str,
    pub id: &'a str,
    pub tracer: Option<&'a dyn Tracer>,
}

impl SpanRef<'_> {
    pub fn record(&self, mut span: Span) {
        let Some(tracer) = self.tracer else {
            return;
        };
        if span.trace.is_empty() {
            span.trace = self.trace.to_string();
        }
        if span.parent.is_empty() {
            span.parent = self.id.to_string();
        }
        tracer.record(span);
    }
}

#[cfg(test)]
mod tests;
