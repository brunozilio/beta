use super::lookup::current;
use super::wire::{clip, signed};
use super::{Kind, Shared, field};
use crate::tools::args;
use crate::tools::mcp::Conn;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

pub struct ConnectorCall {
    pub services: Shared,
}

impl Tool for ConnectorCall {
    fn name(&self) -> &'static str {
        "connector_call"
    }

    fn description(&self) -> &'static str {
        "Run a tool of an MCP service the person connected. List the tools of a service and their arguments first with connector_get. The credentials are added for you and never shown."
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
        let text = Conn::open(ctx.http, &service.url, &headers)?.call(tool, arguments)?;
        Ok(match text.is_empty() {
            true => "(empty answer)".to_string(),
            false => clip(&text),
        })
    }
}
#[cfg(test)]
mod tests {
    use crate::tools::connector::testing::{get, loaded, mcp_rig, offered_tools};
    use crate::tools::testing::{Rig, args};

    #[test]
    fn an_mcp_service_lists_its_tools_and_runs_one_with_the_credentials() {
        let rig = mcp_rig(
            r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"get_issue","description":"Read an issue."}]}}"#,
        );
        let listed = get(&rig, r#"{"service":"atlas"}"#).unwrap();
        assert!(
            listed.contains("- get_issue: Read an issue.") && listed.contains("connector_call")
        );
        let rig = mcp_rig(
            r#"{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"ABC-1: fix"}]}}"#,
        );
        let input =
            args(r#"{"service":"atlas","tool":"get_issue","arguments":"{\"key\":\"ABC-1\"}"}"#);
        assert_eq!(
            offered_tools()[2].run(&rig.ctx(), &input).unwrap(),
            "ABC-1: fix"
        );
        let calls = rig.http.calls.lock().unwrap();
        assert_eq!(calls[2].0, "https://mcp.test/mcp");
        assert!(
            calls[2]
                .1
                .contains(&("Authorization".into(), "Bearer s3cret".into()))
        );
        assert!(calls[2].2.contains(r#""name":"get_issue""#));
    }

    #[test]
    fn each_kind_refuses_the_call_of_the_other_and_says_which_to_use() {
        let rig = Rig::new();
        let tools = offered_tools();
        let post = args(r#"{"service":"atlas","path":"/x","body":"{}"}"#);
        assert!(
            tools[1]
                .run(&rig.ctx(), &post)
                .unwrap_err()
                .contains("connector_call")
        );
        let call = args(r#"{"service":"jira","tool":"get_issue"}"#);
        assert!(
            tools[2]
                .run(&rig.ctx(), &call)
                .unwrap_err()
                .contains("connector_post")
        );
        let list = args(r#"{"service":"atlas","tool":"x","arguments":"[1]"}"#);
        assert!(
            tools[2]
                .run(&rig.ctx(), &list)
                .unwrap_err()
                .contains("JSON object")
        );
        assert!(
            loaded(r#"{"connectors":[{"name":"a","kind":"soap","url":"https://a.test"}]}"#)
                .is_err()
        );
        assert!(rig.http.calls.lock().unwrap().is_empty());
    }
}
