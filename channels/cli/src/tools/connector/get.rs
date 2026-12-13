use super::lookup::{current, found, listing};
use super::mcp::Conn;
use super::skill::{Approved, Asked, loaded, offered};
use super::wire::{Wire, address, answer, sealed, signed};
use super::{Kind, Shared, field};
use crate::tools::args;
use json::Value;
use json::schema::{Schema, optional};
use sdk::{Tool, ToolCtx};

pub struct ConnectorGet {
    pub services: Shared,
    pub approved: Approved,
}

impl Tool for ConnectorGet {
    fn name(&self) -> &'static str {
        "ConnectorGet"
    }

    fn description(&self) -> &'static str {
        "Read from a service the person connected, such as the tracker, the test manager, the wiki or the design tool. With no arguments it lists the services. For an MCP service, pass only `service` to list its tools, skills and events; pass `skill` to load one of its skills once the person approves it, and `file` to read a file of that skill. For a REST service, pass `service` and `path` for an HTTP GET. The credentials are added for you and never shown."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            optional("service", Schema::String, "Name of the service"),
            optional(
                "path",
                Schema::String,
                "REST only: path and query on the service, starting with /",
            ),
            optional(
                "skill",
                Schema::String,
                "MCP only: name of a skill the service offers, to load it",
            ),
            optional(
                "file",
                Schema::String,
                "MCP only, with skill: path of a file of that skill, such as references/checklist.md",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let name = field(input, "service");
        if name.is_empty() {
            return Ok(listing(&self.services.held()));
        }
        if let Ok(place) = found(&self.services, name, Kind::Browser) {
            return Ok(format!(
                "{name} is reached through the person's browser, not by HTTP. Load the browser-tools skill, then open its links in a new tab of your group.\n{}",
                place.about
            ));
        }
        if let Ok(server) = current(ctx, &self.services, name, Kind::Mcp) {
            let headers = signed(&server, &[])?;
            let mut conn = Conn::open(ctx.http, &server.url, &headers)?;
            let asked = Asked {
                service: name,
                skill: field(input, "skill"),
                file: field(input, "file"),
            };
            return match asked.skill {
                "" => offered(&mut conn, name),
                _ => loaded(ctx, &mut conn, &self.approved, &asked),
            };
        }
        let service = current(ctx, &self.services, name, Kind::Rest)?;
        let url = address(&service, args::filled(input, "path")?)?;
        let accept = [("Accept", "application/json")];
        let headers = sealed(
            &Wire::of(ctx, self.services.signers()),
            &service,
            ("GET", &url),
            &accept,
        )?;
        answer(&ctx.http.get(&url, &headers)?)
    }
}
#[cfg(test)]
mod tests;
