use super::lookup::current;
use super::wire::{Wire, address, answer, sealed};
use super::{Kind, Shared, field};
use crate::tools::args;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

pub struct ConnectorPost {
    pub services: Shared,
}

impl Tool for ConnectorPost {
    fn name(&self) -> &'static str {
        "connector_post"
    }

    fn description(&self) -> &'static str {
        "Create or change something on a REST service the person connected, with an HTTP POST, or a PUT when `method` says so, of a JSON body. Use connector_get with no arguments to list the services. The credentials are added for you and never shown."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("service", Schema::String, "Name of the service"),
            required(
                "path",
                Schema::String,
                "Path on the service, starting with /",
            ),
            required("body", Schema::String, "The JSON body to send, as text"),
            optional(
                "method",
                Schema::String,
                "POST (the default) or PUT, as the service's description says",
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
            Kind::Rest,
        )?;
        let url = address(&service, args::filled(input, "path")?)?;
        let body = args::filled(input, "body")?;
        json::parse(body).map_err(|error| format!("body is not valid JSON: {error}"))?;
        let json = ("Content-Type", "application/json");
        let sent = [("Accept", "application/json"), json];
        let method = match field(input, "method") {
            "" | "POST" | "post" => "POST",
            "PUT" | "put" => "PUT",
            other => return Err(format!("method `{other}` is not sent; use POST or PUT")),
        };
        let headers = sealed(
            &Wire::of(ctx, self.services.signers()),
            &service,
            (method, &url),
            &sent,
        )?;
        let reply = match method {
            "PUT" => ctx.http.put(&url, &headers, body)?,
            _ => ctx.http.post(&url, &headers, body)?,
        };
        answer(&reply)
    }
}
#[cfg(test)]
mod tests {
    use crate::tools::connector::testing::offered_tools;
    use testkit::{Rig, args};

    #[test]
    fn post_sends_valid_json_and_is_not_read_only() {
        let rig = Rig::new().http_says(201, r#"{"key":"T-9"}"#);
        let tools = offered_tools();
        assert!(tools[0].read_only() && !tools[1].read_only() && !tools[2].read_only());
        let bad = args(r#"{"service":"jira","path":"/x","body":"{not json"}"#);
        assert!(
            tools[1]
                .run(&rig.ctx(), &bad)
                .unwrap_err()
                .contains("not valid JSON")
        );
        let good = args(r#"{"service":"jira","path":"/x","body":"{\"name\":\"a\"}"}"#);
        assert_eq!(tools[1].run(&rig.ctx(), &good).unwrap(), r#"{"key":"T-9"}"#);
        let calls = rig.http.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].2, r#"{"name":"a"}"#);
    }

    #[test]
    fn a_change_can_be_sent_as_put_and_another_method_is_refused() {
        let rig = Rig::new().http_says(204, "");
        let tools = offered_tools();
        let put = args(
            r#"{"service":"jira","path":"/rest/api/2/issue/ABC-1","body":"{}","method":"PUT"}"#,
        );
        assert_eq!(tools[1].run(&rig.ctx(), &put).unwrap(), "(empty answer)");
        let calls = rig.http.calls.lock().unwrap();
        assert_eq!(calls[0].2, "PUT {}");
        let patch = args(r#"{"service":"jira","path":"/x","body":"{}","method":"DELETE"}"#);
        assert!(
            tools[1]
                .run(&rig.ctx(), &patch)
                .unwrap_err()
                .contains("POST or PUT")
        );
    }
}
