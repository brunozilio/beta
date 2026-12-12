use super::lookup::{current, widened};
use super::wire::{signed, trimmed};
use super::{Kind, Shared, field};
use crate::tools::args;
use crate::tools::connector::mcp::{Conn, Person};
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

pub struct ConnectorCall {
    pub services: Shared,
}

impl Tool for ConnectorCall {
    fn name(&self) -> &'static str {
        "ConnectorCall"
    }

    fn description(&self) -> &'static str {
        "Run a tool of an MCP service the person connected. List the tools of a service and their arguments first with ConnectorGet. The credentials are added for you and never shown."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("service", Schema::String, "Name of the MCP service"),
            required("tool", Schema::String, "Name of the tool on that service"),
            optional(
                "arguments",
                Schema::String,
                "The arguments of the tool as a JSON object, as text",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let service = current(
            ctx,
            &self.services,
            args::filled(input, "service")?,
            Kind::Mcp,
        )?;
        let tool = args::filled(input, "tool")?;
        let arguments = match field(input, "arguments") {
            "" => Value::Object(Vec::new()),
            text => json::parse(text)
                .map_err(|error| format!("arguments is not valid JSON: {error}"))?,
        };
        if arguments.as_object().is_none() {
            return Err("arguments must be a JSON object, such as {\"key\":\"ABC-1\"}".to_string());
        }
        let headers = signed(&service, &[])?;
        let person = Person {
            front: ctx.front,
            clock: ctx.clock,
            who: &service.name,
        };
        let mut conn = Conn::open(ctx.http, &service.url, &headers)?;
        let answer = conn.call(tool, arguments, &person);
        if let Some(wanted) = conn.challenge().filter(|found| found.wants_scope()) {
            return Err(widened(ctx, &self.services, &service, &wanted.scope)?);
        }
        let text = answer?;
        Ok(match text.is_empty() {
            true => "(empty answer)".to_string(),
            false => trimmed(&text),
        })
    }
}
#[cfg(test)]
mod tests;
