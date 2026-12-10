use super::args;
use super::grant::{self, Grant};
use super::mcp::{self, Conn};
use encoding::hmac::hmac_sha256;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::ports::{Clock, Files, Http, Random, Reply};
use sdk::{Tool, ToolCtx};
use std::cell::RefCell;
use std::rc::Rc;

const MAX_CHARS: usize = 30_000;
const LOCAL: [&str; 2] = ["http://localhost", "http://127.0.0.1"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Rest,
    Mcp,
    Browser,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Rest => "REST",
            Kind::Mcp => "MCP",
            Kind::Browser => "BROWSER",
        }
    }
}

pub type Shared = Rc<RefCell<Vec<Service>>>;

const VERACODE: &str = "VERACODE-HMAC-SHA-256";
const VERACODE_VERSION: &str = "vcode_request_version_1";

#[derive(Clone, PartialEq, Eq)]
pub struct Keys {
    id: String,
    key: Vec<u8>,
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Keys")
    }
}

pub struct Wire<'a> {
    pub http: &'a dyn Http,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
}

impl<'a> Wire<'a> {
    fn of(ctx: &'a ToolCtx) -> Wire<'a> {
        Wire {
            http: ctx.http,
            clock: ctx.clock,
            random: ctx.random,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    pub name: String,
    pub kind: Kind,
    pub url: String,
    pub about: String,
    pub headers: Result<Vec<(String, String)>, String>,
    pub keys: Option<Keys>,
    pub signs_in: bool,
    pub header: String,
    pub grant: Option<Grant>,
    pub store: String,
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
    let mut extra = Vec::new();
    let named = value.get("headers").and_then(Value::as_object);
    for (name, given) in named.unwrap_or_default() {
        let given = given.as_str().unwrap_or("");
        let sent = match given.strip_prefix('$') {
            None => given.to_string(),
            Some(name) => variable(name)
                .filter(|found| !found.is_empty())
                .ok_or_else(|| format!("the {name} variable is not set; set it and start again"))?,
        };
        extra.push((name.clone(), sent));
    }
    if field(value, "scheme") == "veracode" || field(value, "auth") == "grant" {
        return Ok(extra);
    }
    let Some(token) = read("token")? else {
        return Ok(extra);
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
    extra.insert(0, (header.to_string(), secret));
    Ok(extra)
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits: Option<Vec<u8>> = text
        .chars()
        .map(|each| each.to_digit(16).map(|digit| digit as u8))
        .collect();
    let digits = digits.filter(|digits| digits.len() % 2 == 0)?;
    Some(
        digits
            .chunks(2)
            .map(|pair| pair[0] * 16 + pair[1])
            .collect(),
    )
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unprefixed(text: &str) -> &str {
    text.split_once('-').map_or(text, |(_, rest)| rest)
}

fn keys(value: &Value, variable: &dyn Fn(&str) -> Option<String>) -> Result<Option<Keys>, String> {
    if field(value, "scheme") != "veracode" {
        return Ok(None);
    }
    let read = |key: &str| {
        let name = field(value, key);
        let found = variable(name).filter(|found| !found.is_empty());
        found.ok_or_else(|| format!("the {name} variable is not set; set it and start again"))
    };
    let (id, key) = (read("user")?, read("token")?);
    let key = unhex(unprefixed(key.trim())).ok_or_else(|| {
        format!(
            "the {} variable is not a Veracode API key; copy it again",
            field(value, "token")
        )
    })?;
    Ok(Some(Keys {
        id: unprefixed(id.trim()).to_string(),
        key,
    }))
}

fn veracode(keys: &Keys, method: &str, url: &str, millis: i64, nonce: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let (host, path) = rest.split_at(rest.find('/')?);
    let data = format!(
        "id={}&host={}&url={path}&method={method}",
        keys.id.to_lowercase(),
        host.to_lowercase()
    );
    let by_nonce = hmac_sha256(&keys.key, &unhex(nonce)?);
    let by_date = hmac_sha256(&by_nonce, millis.to_string().as_bytes());
    let by_version = hmac_sha256(&by_date, VERACODE_VERSION.as_bytes());
    let signature = hex(&hmac_sha256(&by_version, data.as_bytes()));
    Some(format!(
        "{VERACODE} id={},ts={millis},nonce={nonce},sig={signature}",
        keys.id
    ))
}

pub fn service(
    value: &Value,
    variable: &dyn Fn(&str) -> Option<String>,
) -> Result<Service, String> {
    let (name, url) = (field(value, "name"), field(value, "url"));
    let kind = match field(value, "kind") {
        "" | "rest" => Kind::Rest,
        "mcp" => Kind::Mcp,
        "browser" => Kind::Browser,
        other => {
            return Err(format!(
                "the connector {name} has the kind `{other}`; use rest, mcp or browser"
            ));
        }
    };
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
        kind,
        url: url.trim_end_matches('/').to_string(),
        about: field(value, "about").to_string(),
        headers: headers(value, variable).and_then(|found| keys(value, variable).map(|_| found)),
        keys: keys(value, variable).ok().flatten(),
        signs_in: field(value, "auth") == "grant",
        header: field(value, "header").to_string(),
        grant: None,
        store: String::new(),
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
    let store = grant::store(path);
    let services = listed.iter().map(|each| {
        let mut service = service(each, variable)?;
        if service.signs_in {
            service.grant = grant::of(files, &store, &service.name)?;
            service.store = store.clone();
        }
        Ok(service)
    });
    services
        .collect::<Result<Vec<Service>, String>>()
        .map_err(|error| format!("{path}: {error}"))
}

pub fn tools(services: &Shared) -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(ConnectorGet {
            services: Rc::clone(services),
        }),
        Box::new(ConnectorPost {
            services: Rc::clone(services),
        }),
        Box::new(ConnectorCall {
            services: Rc::clone(services),
        }),
    ]
}

fn listing(services: &[Service]) -> String {
    if services.is_empty() {
        return "No service is connected. The person connects one with /connector.".to_string();
    }
    let line = |each: &Service| format!("- {} ({}): {}", each.name, each.kind.label(), each.about);
    let lines: Vec<String> = services.iter().map(line).collect();
    format!("The connected services are:\n{}", lines.join("\n"))
}

fn found(services: &Shared, name: &str, kind: Kind) -> Result<Service, String> {
    let services = services.borrow();
    let known = services.iter().find(|each| each.name == name);
    let service =
        known.ok_or_else(|| format!("there is no service named {name}. {}", listing(&services)))?;
    let other = match service.kind {
        Kind::Mcp => {
            "it is an MCP server: list its tools with connector_get and use connector_call"
        }
        Kind::Rest => "it is a REST service: use connector_get and connector_post with a path",
        Kind::Browser => {
            "it is reached through the browser: load the browser_tools skill and open its links there"
        }
    };
    match service.kind == kind {
        true => Ok(service.clone()),
        false => Err(format!("{name} does not take this call; {other}")),
    }
}

fn current(ctx: &ToolCtx, services: &Shared, name: &str, kind: Kind) -> Result<Service, String> {
    let mut service = found(services, name, kind)?;
    let now = ctx.clock.now_ms();
    let Some(held) = service.grant.clone().filter(|held| grant::stale(held, now)) else {
        return Ok(service);
    };
    let fresh = grant::renewed(ctx.http, &held, now).map_err(|why| {
        format!("the sign-in of {name} ended ({why}); the person connects it again with /connector")
    })?;
    grant::keep(ctx.files, &service.store, name, Some(&fresh))?;
    service.grant = Some(fresh);
    let mut all = services.borrow_mut();
    if let Some(kept) = all.iter_mut().find(|each| each.name == name) {
        *kept = service.clone();
    }
    Ok(service)
}

pub fn offered(http: &dyn Http, service: &Service) -> Result<Vec<Value>, String> {
    let headers = signed(service, &[])?;
    Conn::open(http, &service.url, &headers)?.tools()
}

pub fn reach(wire: &Wire, service: &Service, path: &str) -> Result<(), String> {
    let url = address(service, path)?;
    let headers = sealed(
        wire,
        service,
        ("GET", &url),
        &[("Accept", "application/json")],
    )?;
    answer(&wire.http.get(&url, &headers)?).map(|_| ())
}

fn sealed(
    wire: &Wire,
    service: &Service,
    (method, url): (&str, &str),
    extra: &[(&str, &str)],
) -> Result<Vec<(String, String)>, String> {
    let mut headers = signed(service, extra)?;
    let Some(keys) = &service.keys else {
        return Ok(headers);
    };
    let nonce = wire.random.uuid().replace('-', "");
    let signature = veracode(keys, method, url, wire.clock.now_ms(), &nonce);
    let signature = signature.ok_or("the request could not be signed; try again")?;
    headers.push(("Authorization".to_string(), signature));
    Ok(headers)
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
    match (&service.grant, service.signs_in) {
        (Some(grant), true) if service.header.is_empty() => {
            headers.push((
                "Authorization".to_string(),
                format!("Bearer {}", grant.access),
            ));
        }
        (Some(grant), true) => headers.push((service.header.clone(), grant.access.clone())),
        (None, true) => {
            return Err(format!(
                "{} is not signed in; the person connects it again with /connector",
                service.name
            ));
        }
        _ => {}
    }
    for (name, value) in extra {
        if !headers
            .iter()
            .any(|(sent, _)| sent.eq_ignore_ascii_case(name))
        {
            headers.push(((*name).to_string(), (*value).to_string()));
        }
    }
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
    services: Shared,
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
            return Ok(listing(&self.services.borrow()));
        }
        if let Ok(place) = found(&self.services, name, Kind::Browser) {
            return Ok(format!(
                "{name} is reached through the person's browser, not by HTTP. Load the browser_tools skill, then open its links in a new tab of your group.\n{}",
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

pub struct ConnectorPost {
    services: Shared,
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
        let headers = sealed(&Wire::of(ctx), &service, (method, &url), &sent)?;
        let reply = match method {
            "PUT" => ctx.http.put(&url, &headers, body)?,
            _ => ctx.http.post(&url, &headers, body)?,
        };
        answer(&reply)
    }
}

pub struct ConnectorCall {
    services: Shared,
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
    use super::*;
    use crate::tools::testing::{Rig, args};

    const CONFIG: &str = r#"{"model":"m","connectors":[
        {"name":"jira","url":"https://jira.test/","token":"JIRA_TOKEN","about":"The tracker."},
        {"name":"cloud","url":"https://cloud.test","token":"JIRA_TOKEN","user":"JIRA_USER"},
        {"name":"figma","url":"https://figma.test","token":"FIGMA_TOKEN","header":"X-Figma-Token"},
        {"name":"open","url":"http://localhost:8080"},
        {"name":"zephyr","url":"https://zephyr.test","token":"ZEPHYR_TOKEN"},
        {"name":"atlas","kind":"mcp","url":"https://mcp.test/mcp","token":"JIRA_TOKEN","about":"Jira by MCP."}]}"#;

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

    fn offered_tools() -> Vec<Box<dyn Tool>> {
        tools(&Rc::new(RefCell::new(loaded(CONFIG).unwrap())))
    }

    fn get(rig: &Rig, input: &str) -> Result<String, String> {
        offered_tools()[0].run(&rig.ctx(), &args(input))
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
    fn with_no_connector_the_tools_say_how_to_connect_one_and_see_one_added_later() {
        let rig = Rig::new();
        let none = load(&rig.files, "/home/config.json", &variable).unwrap();
        assert!(none.is_empty() && loaded(r#"{"model":"m"}"#).unwrap().is_empty());
        let shared = Rc::new(RefCell::new(none));
        let tools = tools(&shared);
        assert!(
            tools[0]
                .run(&rig.ctx(), &args("{}"))
                .unwrap()
                .contains("/connector")
        );
        shared.borrow_mut().extend(loaded(CONFIG).unwrap());
        assert!(
            tools[0]
                .run(&rig.ctx(), &args("{}"))
                .unwrap()
                .contains("- jira (REST)")
        );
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
        assert!(listed.contains("- jira (REST): The tracker."));
        assert!(listed.contains("- atlas (MCP): Jira by MCP."));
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

    const READY: &str = r#"{"jsonrpc":"2.0","id":1,"result":{}}"#;

    fn mcp_rig(answer: &str) -> Rig {
        Rig::new()
            .http_says(200, READY)
            .http_says(202, "")
            .http_says(200, answer)
    }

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

    const SIGNED: &str = r#"{"connectors":[
        {"name":"veracode","url":"https://api.veracode.com","scheme":"veracode","user":"VERA_ID","token":"VERA_KEY"},
        {"name":"github","url":"https://api.github.test","token":"JIRA_TOKEN",
         "headers":{"Accept":"application/vnd.github+json","X-Second":"$JIRA_USER"}}]}"#;

    fn more(name: &str) -> Option<String> {
        match name {
            "VERA_ID" => Some("vera01ei-3ddaeeb10ca690df3fee5e3bd1c329fa".to_string()),
            "VERA_KEY" => Some(format!("vera01es-{}", "0123456789abcdef".repeat(8))),
            other => variable(other),
        }
    }

    fn signed_tools() -> Vec<Box<dyn Tool>> {
        let rig = Rig::new().with_file("/home/config.json", SIGNED);
        let services = load(&rig.files, "/home/config.json", &more).unwrap();
        tools(&Rc::new(RefCell::new(services)))
    }

    #[test]
    fn a_veracode_call_is_signed_with_the_key_chain_and_the_keys_never_show() {
        let rig = Rig::new().http_says(200, "{}");
        let input =
            args(r#"{"service":"veracode","path":"/appsec/v1/applications?page=0&size=100"}"#);
        signed_tools()[0].run(&rig.ctx(), &input).unwrap();
        let calls = rig.http.calls.lock().unwrap();
        let expected = "VERACODE-HMAC-SHA-256 id=3ddaeeb10ca690df3fee5e3bd1c329fa,ts=1700000000123,nonce=000102030405060708090a0b0c0d0e0f,sig=70efdd004ee88f27c06d7e38b108c0b1a71f2629a76a2976751bf85d142e4ad3";
        assert!(
            calls[0]
                .1
                .contains(&("Authorization".into(), expected.into()))
        );
        let services = load(&Rig::new().with_file("/c", SIGNED).files, "/c", &more).unwrap();
        assert!(!format!("{:?}", services[0].keys).contains("0123"));
    }

    #[test]
    fn extra_headers_are_sent_from_text_or_a_variable_and_replace_the_default_of_the_same_name() {
        let rig = Rig::new().http_says(200, "{}");
        let input = args(r#"{"service":"github","path":"/user"}"#);
        signed_tools()[0].run(&rig.ctx(), &input).unwrap();
        let calls = rig.http.calls.lock().unwrap();
        let sent = &calls[0].1;
        assert!(sent.contains(&("Authorization".into(), "Bearer s3cret".into())));
        assert!(sent.contains(&("X-Second".into(), "ana@corp.test".into())));
        let accepts: Vec<_> = sent.iter().filter(|(name, _)| name == "Accept").collect();
        assert_eq!(
            accepts,
            [&(
                "Accept".to_string(),
                "application/vnd.github+json".to_string()
            )]
        );
        let missing =
            r#"{"connectors":[{"name":"a","url":"https://a.test","headers":{"X":"$NOPE"}}]}"#;
        assert!(
            loaded(missing).unwrap()[0]
                .headers
                .clone()
                .unwrap_err()
                .contains("NOPE")
        );
    }

    #[test]
    fn a_signed_in_service_sends_its_token_renews_it_when_it_ends_and_keeps_the_new_one() {
        let config = r#"{"connectors":[{"name":"docs","kind":"mcp","url":"https://mcp.test/mcp","auth":"grant"}]}"#;
        let rig = Rig::new().with_file("/home/config.json", config);
        let missing = load(&rig.files, "/home/config.json", &variable).unwrap();
        let tools_without = tools(&Rc::new(RefCell::new(missing)));
        let list = args(r#"{"service":"docs"}"#);
        let error = tools_without[0].run(&rig.ctx(), &list).unwrap_err();
        assert!(error.contains("/connector") && rig.http.calls.lock().unwrap().is_empty());
        let held = Grant {
            access: "old".to_string(),
            refresh: "again".to_string(),
            expires_ms: 1,
            token_url: "https://as.test/token".to_string(),
            client_id: "c1".to_string(),
            client_secret: String::new(),
        };
        grant::keep(&rig.files, "/home/grants.json", "docs", Some(&held)).unwrap();
        let rig = rig
            .http_says(200, r#"{"access_token":"new","expires_in":3600}"#)
            .http_says(200, READY)
            .http_says(202, "")
            .http_says(200, r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}"#);
        let services = load(&rig.files, "/home/config.json", &variable).unwrap();
        tools(&Rc::new(RefCell::new(services)))[0]
            .run(&rig.ctx(), &list)
            .unwrap();
        let calls = rig.http.calls.lock().unwrap();
        assert_eq!(calls[0].0, "https://as.test/token");
        assert!(
            calls[1]
                .1
                .contains(&("Authorization".into(), "Bearer new".into()))
        );
        let kept = grant::of(&rig.files, "/home/grants.json", "docs")
            .unwrap()
            .unwrap();
        assert_eq!(kept.access, "new");
    }

    #[test]
    fn a_service_reached_through_the_browser_says_how_and_refuses_http_calls() {
        let config = r#"{"connectors":[
            {"name":"figma","kind":"browser","url":"https://www.figma.com","about":"Open the file link."},
            {"name":"sonar","url":"https://sonar.test","auth":"grant","header":"X-Key"}]}"#;
        let rig = Rig::new().with_file("/home/config.json", config);
        let held = Grant {
            access: "typed".to_string(),
            ..Grant::default()
        };
        grant::keep(&rig.files, "/home/grants.json", "sonar", Some(&held)).unwrap();
        let rig = rig.http_says(200, "{}");
        let services = load(&rig.files, "/home/config.json", &variable).unwrap();
        let tools = tools(&Rc::new(RefCell::new(services)));
        let said = tools[0]
            .run(&rig.ctx(), &args(r#"{"service":"figma"}"#))
            .unwrap();
        assert!(said.contains("browser_tools") && said.contains("Open the file link."));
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
