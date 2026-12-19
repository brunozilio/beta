use crate::link::{Link, field, text};
use crate::reach;
use json::Value;
use json::schema::Schema;
use sdk::{Image, Output, Tool, ToolCtx};
use std::sync::Arc;
use wire::codec::{Fields, get, interned};

pub(crate) struct Remote {
    name: &'static str,
    description: &'static str,
    schema: Value,
    read_only: bool,
    preview: bool,
    link: Arc<Link>,
}

impl Remote {
    pub(crate) fn take(value: &Value, link: &Arc<Link>) -> Result<Remote, String> {
        let name: String = get(value, "name")?;
        let description: String = get(value, "description")?;
        let flag = |key: &str| value.get(key) == Some(&Value::Bool(true));
        let schema = match value.get("schema") {
            Some(schema @ Value::Object(_)) => schema.clone(),
            _ => {
                return Err(format!(
                    "the tool {name} has no schema; give the JSON Schema of its arguments as an object"
                ));
            }
        };
        Ok(Remote {
            name: interned(&name)?,
            description: interned(&description)?,
            schema,
            read_only: flag("read_only"),
            preview: flag("preview"),
            link: Arc::clone(link),
        })
    }

    fn params(&self, ctx: &ToolCtx, args: &Value) -> Vec<(String, Value)> {
        let session = Fields::new()
            .with("id", &self.link.session())
            .value("metadata", self.link.metadata());
        let agent = Fields::new().with("thread", &ctx.agent.to_string());
        let (trace, id) = ctx.core.map(|core| core.span()).unwrap_or_default();
        let turn = ctx.core.map(|core| core.turn()).unwrap_or_default();
        let by = ctx
            .core
            .and_then(|core| core.by().map(|by| crate::hooks::by(&by)));
        let context = Fields::new()
            .value("session", session.done())
            .value("turn", crate::hooks::turned(&turn))
            .value("agent", agent.done())
            .value("by", by.unwrap_or(Value::Null))
            .with("root", &ctx.root.to_string())
            .value("span", crate::link::span(&trace, &id));
        vec![
            field("tool", text(self.name)),
            field("args", args.clone()),
            field("ctx", context.done()),
        ]
    }
}

fn output(answer: &Value) -> Result<Output, String> {
    if let Some(said) = answer.as_str() {
        return Ok(Output::from(said.to_string()));
    }
    let images: Option<Vec<Image>> = get(answer, "images")?;
    Ok(Output {
        text: get(answer, "text")?,
        images: images.unwrap_or_default(),
    })
}

impl Tool for Remote {
    fn name(&self) -> &'static str {
        self.name
    }

    fn description(&self) -> &'static str {
        self.description
    }

    fn schema(&self) -> Schema {
        Schema::Declared(Box::new(self.schema.clone()))
    }

    fn read_only(&self) -> bool {
        self.read_only
    }

    fn run(&self, ctx: &ToolCtx, args: &Value) -> Result<String, String> {
        self.run_output(ctx, args).map(|output| output.text)
    }

    fn run_output(&self, ctx: &ToolCtx, args: &Value) -> Result<Output, String> {
        let serve = |method: &str, params: &Value| match ctx.core {
            Some(core) => reach::core(core, method, params),
            None => reach::absent(method, params),
        };
        let answer = self.link.call("tool.run", self.params(ctx, args), &serve)?;
        if let Some(metadata) = answer
            .get("metadata")
            .filter(|kept| kept.as_object().is_some())
        {
            if let Some(core) = ctx.core {
                core.set_metadata(metadata.clone());
            }
            self.link.keep(metadata.clone());
        }
        output(&answer).map_err(|error| {
            format!(
                "the tool {} answered in a shape the engine does not read ({error}); answer a text or {{text, images}}",
                self.name
            )
        })
    }

    fn preview(&self, ctx: &ToolCtx, args: &Value) -> Option<String> {
        if !self.preview {
            return None;
        }
        let answer = self
            .link
            .call("tool.preview", self.params(ctx, args), &reach::absent);
        answer.ok()?.as_str().map(str::to_string)
    }
}
