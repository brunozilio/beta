use super::Wire;
use json::Value;
use sdk::workflow::fields::{Fields, object, optional, signed, string, unsigned};
use sdk::workflow::{Mark, Span, Work};

const SPAN: [&str; 11] = [
    "trace", "id", "parent", "run", "workflow", "version", "work", "marks", "start_ms", "end_ms",
    "error",
];
const MARK: [&str; 3] = ["at_ms", "name", "attributes"];

fn attributes(pairs: &[(String, Value)]) -> Value {
    Value::Object(pairs.to_vec())
}

impl Wire for Work {
    fn put(&self) -> Value {
        let kind = |name: &str| ("type", string(name));
        match self {
            Work::Run { call, outcome } => object(vec![
                kind("run"),
                ("call", string(call)),
                ("outcome", string(outcome)),
            ]),
            Work::Step {
                node,
                visit,
                attempt,
                key,
                outcome,
            } => object(vec![
                kind("step"),
                ("node", string(node)),
                ("visit", unsigned(u64::from(*visit))),
                ("attempt", unsigned(u64::from(*attempt))),
                ("key", string(key)),
                ("outcome", string(outcome)),
            ]),
            Work::Custom {
                name,
                attributes: pairs,
            } => object(vec![
                kind("custom"),
                ("name", string(name)),
                ("attributes", attributes(pairs)),
            ]),
        }
    }

    fn take(value: &Value) -> Result<Self, String> {
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let known: &[&str] = match kind {
            "run" => &["type", "call", "outcome"],
            "step" => &["type", "node", "visit", "attempt", "key", "outcome"],
            "custom" => &["type", "name", "attributes"],
            _ => return Err("work.type must be run, step or custom".to_string()),
        };
        let fields = Fields::of(value, &format!("work ({kind})"), known)?;
        Ok(match kind {
            "run" => Work::Run {
                call: fields.name("call")?,
                outcome: fields.id("outcome")?,
            },
            "step" => Work::Step {
                node: fields.name("node")?,
                visit: fields.count("visit")?,
                attempt: fields.count("attempt")?,
                key: fields.id("key")?,
                outcome: fields.id("outcome")?,
            },
            _ => Work::Custom {
                name: fields.name("name")?,
                attributes: fields.attributes("attributes")?,
            },
        })
    }
}

impl Wire for Mark {
    fn put(&self) -> Value {
        object(vec![
            ("at_ms", signed(self.at_ms)),
            ("name", string(&self.name)),
            ("attributes", attributes(&self.attributes)),
        ])
    }

    fn take(value: &Value) -> Result<Self, String> {
        let fields = Fields::of(value, "mark", &MARK)?;
        Ok(Mark {
            at_ms: fields.time("at_ms")?,
            name: fields.name("name")?,
            attributes: fields.attributes("attributes")?,
        })
    }
}

impl Wire for Span {
    fn put(&self) -> Value {
        object(vec![
            ("trace", string(&self.trace)),
            ("id", string(&self.id)),
            ("parent", string(&self.parent)),
            ("run", string(&self.run)),
            ("workflow", string(&self.workflow)),
            ("version", unsigned(u64::from(self.version))),
            ("work", self.work.put()),
            ("marks", self.marks.put()),
            ("start_ms", signed(self.start_ms)),
            ("end_ms", signed(self.end_ms)),
            ("error", optional(self.error.as_deref(), string)),
        ])
    }

    fn take(value: &Value) -> Result<Self, String> {
        let fields = Fields::of(value, "span", &SPAN)?;
        let marks = fields.list_or("marks")?.iter().map(Mark::take);
        let span = Span {
            trace: fields.id("trace")?,
            id: fields.id("id")?,
            parent: fields.id("parent")?,
            run: fields.id("run")?,
            workflow: fields.id("workflow")?,
            version: fields.count("version")?,
            work: Work::take(fields.required("work")?)?,
            marks: marks.collect::<Result<_, _>>()?,
            start_ms: fields.time("start_ms")?,
            end_ms: fields.time("end_ms")?,
            error: fields.text_or("error")?,
        };
        if span.end_ms < span.start_ms {
            return Err(
                "span.end_ms comes before span.start_ms; end a span after it starts".to_string(),
            );
        }
        Ok(span)
    }
}
