use super::lookup::{current, found, listing};
use super::wire::{Wire, address, answer, clip, offered, sealed};
use super::{Kind, Shared, field};
use crate::tools::args;
use crate::tools::connector::mcp;
use json::Value;
use json::schema::{Schema, optional};
use sdk::{Tool, ToolCtx};

pub struct ConnectorGet {
    pub services: Shared,
}

impl Tool for ConnectorGet {
    fn name(&self) -> &'static str {
        "connector_get"
    }

    fn description(&self) -> &'static str {
        "Read from a service the person connected, such as the tracker, the test manager, the wiki or the design tool. With no arguments it lists the services. For an MCP service, pass only `service` to list its tools and their arguments. For a REST service, pass `service` and `path` for an HTTP GET. The credentials are added for you and never shown."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            optional("service", Schema::String, "Name of the service"),
            optional(
                "path",
                Schema::String,
                "REST only: path and query on the service, starting with /",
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
            let tools = offered(ctx.http, &server)?;
            let lines: Vec<String> = tools.iter().map(mcp::described).collect();
            return Ok(clip(&format!(
                "{name} offers these tools; run one with connector_call:\n{}",
                lines.join("\n")
            )));
        }
        let service = current(ctx, &self.services, name, Kind::Rest)?;
        let url = address(&service, args::filled(input, "path")?)?;
        let accept = [("Accept", "application/json")];
        let headers = sealed(&Wire::of(ctx), &service, ("GET", &url), &accept)?;
        answer(&ctx.http.get(&url, &headers)?)
    }
}
#[cfg(test)]
mod tests {
    use crate::tools::connector::grant::{self, Grant};
    use crate::tools::connector::testing::{get, variable};
    use crate::tools::connector::{config::load, tools};
    use testkit::{Rig, args};

    #[test]
    fn get_reads_a_path_with_the_credentials_and_never_shows_them() {
        let rig = Rig::new().http_says(200, r#"{"key":"ABC-1"}"#);
        let out = get(
            &rig,
            r#"{"service":"jira","path":"/rest/api/2/issue/ABC-1"}"#,
        )
        .unwrap();
        assert_eq!(out, r#"{"key":"ABC-1"}"#);
        let calls = rig.http.calls.lock().unwrap();
        assert_eq!(calls[0].0, "https://jira.test/rest/api/2/issue/ABC-1");
        assert!(
            calls[0]
                .1
                .contains(&("Authorization".into(), "Bearer s3cret".into()))
        );
        assert!(!out.contains("s3cret"));
    }

    #[test]
    fn a_path_cannot_leave_the_service_and_a_missing_token_says_what_to_set() {
        let rig = Rig::new();
        for path in [
            "https://evil.test/x",
            "@evil.test/x",
            "/a b",
            "/x?u=http://evil.test",
        ] {
            let input = format!(r#"{{"service":"jira","path":"{path}"}}"#);
            assert!(get(&rig, &input).is_err(), "{path}");
        }
        let missing = get(&rig, r#"{"service":"zephyr","path":"/x"}"#).unwrap_err();
        assert!(missing.contains("zephyr cannot be reached") && missing.contains("ZEPHYR_TOKEN"));
        assert!(rig.http.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn a_watch_fetches_a_rest_answer_whole_and_never_an_mcp_one() {
        use crate::tools::connector::testing::{CONFIG, loaded};
        use crate::tools::connector::{Wire, fetched};
        let services = loaded(CONFIG).unwrap();
        let rig = Rig::new().http_says(200, &"x".repeat(40_000));
        let ctx = rig.ctx();
        let body = fetched(&Wire::of(&ctx), &services[0], "/rest/api/2/search").unwrap();
        assert_eq!(body.len(), 40_000);
        let refused = Rig::new().http_says(503, "down");
        let ctx = refused.ctx();
        let error = fetched(&Wire::of(&ctx), &services[0], "/x").unwrap_err();
        assert_eq!(error, "jira answered 503:\ndown");
        let error = fetched(&Wire::of(&ctx), &services[5], "/x").unwrap_err();
        assert!(error.contains("not a REST service"));
    }

    #[test]
    fn a_refusal_from_the_service_is_an_error_with_its_status() {
        let rig = Rig::new().http_says(404, "no such issue");
        let error = get(&rig, r#"{"service":"jira","path":"/rest/api/2/issue/X-1"}"#);
        assert_eq!(
            error.unwrap_err(),
            "the service answered 404:\nno such issue"
        );
    }

    #[test]
    fn a_service_reached_through_the_browser_says_how_and_refuses_http_calls() {
        let config = r#"{"connectors":[
            {"name":"figma","kind":"browser","url":"https://www.figma.com","about":"Open the file link."},
            {"name":"sonar","url":"https://sonar.test","auth":"grant","header":"X-Key"}]}"#;
        let config = json::parse(config).unwrap();
        let rig = Rig::new();
        let held = Grant {
            access: "typed".to_string(),
            ..Grant::default()
        };
        grant::keep(&rig.vault, "sonar", Some(&held)).unwrap();
        let rig = rig.http_says(200, "{}");
        let services = load(&config, &variable(), &rig.vault).unwrap();
        let tools = tools(&super::super::Shared::new(services));
        let said = tools[0]
            .run(&rig.ctx(), &args(r#"{"service":"figma"}"#))
            .unwrap();
        assert!(said.contains("browser-tools") && said.contains("Open the file link."));
        let post = args(r#"{"service":"figma","path":"/x","body":"{}"}"#);
        assert!(
            tools[1]
                .run(&rig.ctx(), &post)
                .unwrap_err()
                .contains("through the browser")
        );
        let listed = tools[0].run(&rig.ctx(), &args("{}")).unwrap();
        assert!(listed.contains("- figma (BROWSER)"));
        tools[0]
            .run(&rig.ctx(), &args(r#"{"service":"sonar","path":"/api/x"}"#))
            .unwrap();
        let calls = rig.http.calls.lock().unwrap();
        assert!(calls[0].1.contains(&("X-Key".into(), "typed".into())));
        assert_eq!(calls.len(), 1);
    }
}
