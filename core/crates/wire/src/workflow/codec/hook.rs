mod event;

use super::Wire;
use json::Value;
use sdk::workflow::fields::{Fields, object, optional, string, strings, unsigned};
use sdk::workflow::{Failure, HookCtx, HookResult, SpanRef, Tracer, Update};

const CONTEXT: [&str; 8] = [
    "run", "workflow", "version", "node", "visit", "attempt", "trace", "span",
];
const RESULT: [&str; 3] = ["block", "update", "notes"];
const UPDATE: [&str; 3] = ["input", "output", "failure"];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Context {
    pub run: String,
    pub workflow: String,
    pub version: u32,
    pub node: Option<String>,
    pub visit: u32,
    pub attempt: u32,
    pub trace: String,
    pub span: String,
}

impl Context {
    pub fn of(ctx: &HookCtx) -> Context {
        Context {
            run: ctx.run.to_string(),
            workflow: ctx.workflow.to_string(),
            version: ctx.version,
            node: ctx.node.map(str::to_string),
            visit: ctx.visit,
            attempt: ctx.attempt,
            trace: ctx.span.trace.to_string(),
            span: ctx.span.id.to_string(),
        }
    }

    pub fn ctx<'a>(&'a self, tracer: Option<&'a dyn Tracer>) -> HookCtx<'a> {
        HookCtx {
            run: &self.run,
            workflow: &self.workflow,
            version: self.version,
            node: self.node.as_deref(),
            visit: self.visit,
            attempt: self.attempt,
            span: SpanRef {
                trace: &self.trace,
                id: &self.span,
                tracer,
            },
        }
    }
}

impl Wire for Context {
    fn put(&self) -> Value {
        object(vec![
            ("run", string(&self.run)),
            ("workflow", string(&self.workflow)),
            ("version", unsigned(u64::from(self.version))),
            ("node", optional(self.node.as_deref(), string)),
            ("visit", unsigned(u64::from(self.visit))),
            ("attempt", unsigned(u64::from(self.attempt))),
            ("trace", string(&self.trace)),
            ("span", string(&self.span)),
        ])
    }

    fn take(value: &Value) -> Result<Self, String> {
        let fields = Fields::of(value, "hook context", &CONTEXT)?;
        Ok(Context {
            run: fields.name("run")?,
            workflow: fields.name("workflow")?,
            version: fields.count("version")?,
            node: fields.name_or("node")?,
            visit: fields.count("visit")?,
            attempt: fields.count("attempt")?,
            trace: fields.id("trace")?,
            span: fields.id("span")?,
        })
    }
}

impl Wire for Update {
    fn put(&self) -> Value {
        match self {
            Update::Input(input) => object(vec![("input", input.clone())]),
            Update::Output(output) => object(vec![("output", output.clone())]),
            Update::Failure(failure) => object(vec![("failure", failure.to_json())]),
        }
    }

    fn take(value: &Value) -> Result<Self, String> {
        let fields = Fields::of(value, "update", &UPDATE)?;
        let given = UPDATE.iter().filter(|key| fields.raw(key).is_some());
        if given.count() != 1 {
            return Err(
                "update must give exactly one of \"input\", \"output\" or \"failure\"".to_string(),
            );
        }
        if let Some(input) = fields.raw("input") {
            return Ok(Update::Input(input.clone()));
        }
        if let Some(output) = fields.raw("output") {
            return Ok(Update::Output(output.clone()));
        }
        let failure = fields.required("failure")?;
        Failure::from_json(failure).map(Update::Failure)
    }
}

impl Wire for HookResult {
    fn put(&self) -> Value {
        object(vec![
            ("block", optional(self.block.as_deref(), string)),
            ("update", self.update.put()),
            ("notes", strings(&self.notes)),
        ])
    }

    fn take(value: &Value) -> Result<Self, String> {
        let fields = Fields::of(value, "hook result", &RESULT)?;
        let update = fields.optional("update").map(Update::take);
        Ok(HookResult {
            block: fields.text_or("block")?,
            update: update.transpose()?,
            notes: fields.texts_or("notes")?,
        })
    }
}
