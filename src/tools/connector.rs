use super::args;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::ports::{Files, Reply};
use sdk::{Tool, ToolCtx};
use std::rc::Rc;

const MAX_CHARS: usize = 30_000;
const LOCAL: [&str; 2] = ["http://localhost", "http://127.0.0.1"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    pub name: String,
    pub url: String,
    pub about: String,
    pub headers: Result<Vec<(String, String)>, String>,
}

fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn named(name: &str) -> bool {
    let plain =
        |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_';
    !name.is_empty() && name.chars().all(plain)
}

fn headers(
    value: &Value,
    variable: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<(String, String)>, String> {
    let read = |key: &str| match field(value, key) {
        "" => Ok(None),
        name => match variable(name).filter(|found| !found.is_empty()) {
            Some(found) => Ok(Some(found)),
            None => Err(format!(
                "the {name} variable is not set; set it and start again"
            )),
        },
    };
    let Some(token) = read("token")? else {
        return Ok(Vec::new());
    };
    let header = match field(value, "header") {
        "" => "Authorization",
        header => header,
    };
    let secret = match (read("user")?, header) {
        (Some(user), _) => format!(
            "Basic {}",
            encoding::base64::encode(format!("{user}:{token}").as_bytes())
        ),
        (None, "Authorization") => format!("Bearer {token}"),
        (None, _) => token,
    };
    Ok(vec![(header.to_string(), secret)])
}

fn service(value: &Value, variable: &dyn Fn(&str) -> Option<String>) -> Result<Service, String> {
    let (name, url) = (field(value, "name"), field(value, "url"));
    if !named(name) {
        return Err(format!(
            "a connector is named `{name}`; use lower-case letters, digits and _"
        ));
    }
    let safe = url.starts_with("https://") || LOCAL.iter().any(|local| url.starts_with(local));
    if !safe {
        return Err(format!(
            "the connector {name} has the url `{url}`; it must start with https://"
        ));
    }
    Ok(Service {
        name: name.to_string(),
        url: url.trim_end_matches('/').to_string(),
        about: field(value, "about").to_string(),
        headers: headers(value, variable),
    })
}

pub fn load(
    files: &dyn Files,
    path: &str,
    variable: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<Service>, String> {
    if !files.exists(path) {
        return Ok(Vec::new());
    }
    let config = json::parse(&files.read(path)?)
        .map_err(|error| format!("{path} is not valid JSON ({error}); fix or delete it"))?;
    let listed = match config.get("connectors") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(listed)) => listed,
        Some(_) => return Err(format!("{path}: `connectors` must be a list")),
    };
    let services = listed.iter().map(|each| service(each, variable));
    services
        .collect::<Result<Vec<Service>, String>>()
        .map_err(|error| format!("{path}: {error}"))
}

pub fn tools(services: Vec<Service>) -> Vec<Box<dyn Tool>> {
    if services.is_empty() {
        return Vec::new();
    }
    let services = Rc::new(services);
    vec![
        Box::new(ConnectorGet {
            services: Rc::clone(&services),
        }),
        Box::new(ConnectorPost { services }),
    ]
}

fn listing(services: &[Service]) -> String {
    let line = |each: &Service| format!("- {}: {}", each.name, each.about);
    let lines: Vec<String> = services.iter().map(line).collect();
    format!("The connected services are:\n{}", lines.join("\n"))
}

fn found<'a>(services: &'a [Service], name: &str) -> Result<&'a Service, String> {
    let known = services.iter().find(|each| each.name == name);
    known.ok_or_else(|| format!("there is no service named {name}. {}", listing(services)))
}

fn address(service: &Service, path: &str) -> Result<String, String> {
    let odd = |letter: char| letter.is_whitespace() || letter.is_control();
    if !path.starts_with('/') || path.contains("://") || path.contains(odd) {
        return Err(format!(
            "`{path}` is not a path on {}; start it with / and leave the address of the service out",
            service.name
        ));
    }
    Ok(format!("{}{path}", service.url))
}

fn signed(service: &Service, extra: &[(&str, &str)]) -> Result<Vec<(String, String)>, String> {
    let mut headers = service
        .headers
        .clone()
        .map_err(|why| format!("{} cannot be reached: {why}", service.name))?;
    let owned = |(name, value): &(&str, &str)| ((*name).to_string(), (*value).to_string());
    headers.extend(extra.iter().map(owned));
    Ok(headers)
}

fn clip(text: &str) -> String {
    if text.chars().count() <= MAX_CHARS {
        return text.to_string();
    }
    let kept: String = text.chars().take(MAX_CHARS).collect();
    format!(
        "{kept}\n... answer cut at {MAX_CHARS} characters; ask for fewer fields or a smaller page"
    )
}

fn answer(reply: &Reply) -> Result<String, String> {
    let text = clip(&reply.body);
    match reply.status {
        200..=299 if text.is_empty() => Ok("(empty answer)".to_string()),
        200..=299 => Ok(text),
        status => Err(format!("the service answered {status}:\n{text}")),
    }
}

pub struct ConnectorGet {
    services: Rc<Vec<Service>>,
}

impl Tool for ConnectorGet {
    fn name(&self) -> &'static str {
        "connector_get"
    }

    fn description(&self) -> &'static str {
        "Read from a service the person connected, such as the tracker, the test manager, the wiki or the design tool, with an HTTP GET. Call it with no arguments to list the services and what each one is. The credentials are added for you and never shown."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            optional("service", Schema::String, "Name of the service"),
            optional(
                "path",
                Schema::String,
                "Path and query on the service, starting with /",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let name = field(input, "service");
        if name.is_empty() {
            return Ok(listing(&self.services));
        }
        let service = found(&self.services, name)?;
        let url = address(service, args::filled(input, "path")?)?;
        let headers = signed(service, &[("Accept", "application/json")])?;
        answer(&ctx.http.get(&url, &headers)?)
    }
}

pub struct ConnectorPost {
    services: Rc<Vec<Service>>,
}

impl Tool for ConnectorPost {
    fn name(&self) -> &'static str {
        "connector_post"
    }

    fn description(&self) -> &'static str {
        "Create or change something on a service the person connected, with an HTTP POST of a JSON body. Use connector_get with no arguments to list the services. The credentials are added for you and never shown."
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
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let service = found(&self.services, args::filled(input, "service")?)?;
        let url = address(service, args::filled(input, "path")?)?;
        let body = args::filled(input, "body")?;
        json::parse(body).map_err(|error| format!("body is not valid JSON: {error}"))?;
        let json = ("Content-Type", "application/json");
        let headers = signed(service, &[("Accept", "application/json"), json])?;
        answer(&ctx.http.post(&url, &headers, body)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::{Rig, args};

    const CONFIG: &str = r#"{"model":"m","connectors":[
        {"name":"jira","url":"https://jira.test/","token":"JIRA_TOKEN","about":"The tracker."},
        {"name":"cloud","url":"https://cloud.test","token":"JIRA_TOKEN","user":"JIRA_USER"},
        {"name":"figma","url":"https://figma.test","token":"FIGMA_TOKEN","header":"X-Figma-Token"},
        {"name":"open","url":"http://localhost:8080"},
        {"name":"zephyr","url":"https://zephyr.test","token":"ZEPHYR_TOKEN"}]}"#;

    fn variable(name: &str) -> Option<String> {
        match name {
            "JIRA_TOKEN" => Some("s3cret".to_string()),
            "JIRA_USER" => Some("ana@corp.test".to_string()),
            "FIGMA_TOKEN" => Some("fig".to_string()),
            _ => None,
        }
    }

    fn loaded(config: &str) -> Result<Vec<Service>, String> {
        let rig = Rig::new().with_file("/home/config.json", config);
        load(&rig.files, "/home/config.json", &variable)
    }

    fn get(rig: &Rig, input: &str) -> Result<String, String> {
        let tools = tools(loaded(CONFIG).unwrap());
        tools[0].run(&rig.ctx(), &args(input))
    }

    #[test]
    fn each_service_is_signed_the_way_its_entry_says() {
        let services = loaded(CONFIG).unwrap();
        let header = |at: usize| services[at].headers.clone().unwrap();
        assert_eq!(services[0].url, "https://jira.test");
        assert_eq!(
            header(0),
            vec![("Authorization".into(), "Bearer s3cret".into())]
        );
        assert_eq!(
            header(1),
            vec![(
                "Authorization".into(),
                "Basic YW5hQGNvcnAudGVzdDpzM2NyZXQ=".into()
            )]
        );
        assert_eq!(header(2), vec![("X-Figma-Token".into(), "fig".into())]);
        assert!(header(3).is_empty());
        assert!(
            services[4]
                .headers
                .clone()
                .unwrap_err()
                .contains("ZEPHYR_TOKEN")
        );
    }

    #[test]
    fn no_file_or_no_connectors_offers_no_tools() {
        let rig = Rig::new();
        let none = load(&rig.files, "/home/config.json", &variable).unwrap();
        assert!(tools(none).is_empty());
        assert!(loaded(r#"{"model":"m"}"#).unwrap().is_empty());
    }

    #[test]
    fn a_bad_entry_is_refused_at_the_start_with_what_to_fix() {
        let plain = loaded(r#"{"connectors":[{"name":"jira","url":"http://jira.test"}]}"#);
        assert!(plain.unwrap_err().contains("must start with https://"));
        let name = loaded(r#"{"connectors":[{"name":"My Jira","url":"https://jira.test"}]}"#);
        assert!(name.unwrap_err().contains("lower-case"));
        assert!(
            loaded(r#"{"connectors":{}}"#)
                .unwrap_err()
                .contains("must be a list")
        );
    }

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
    fn no_arguments_lists_the_services_and_an_unknown_one_says_which_exist() {
        let rig = Rig::new();
        let listed = get(&rig, "{}").unwrap();
        assert!(listed.contains("- jira: The tracker."));
        let unknown = get(&rig, r#"{"service":"nope","path":"/x"}"#).unwrap_err();
        assert!(unknown.contains("no service named nope") && unknown.contains("- figma"));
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
    fn a_refusal_from_the_service_is_an_error_with_its_status() {
        let rig = Rig::new().http_says(404, "no such issue");
        let error = get(&rig, r#"{"service":"jira","path":"/rest/api/2/issue/X-1"}"#);
        assert_eq!(
            error.unwrap_err(),
            "the service answered 404:\nno such issue"
        );
    }

    #[test]
    fn post_sends_valid_json_and_is_not_read_only() {
        let rig = Rig::new().http_says(201, r#"{"key":"T-9"}"#);
        let tools = tools(loaded(CONFIG).unwrap());
        assert!(tools[0].read_only() && !tools[1].read_only());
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
}
