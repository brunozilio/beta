use super::veracode::veracode;
use super::{Kind, Service};
use crate::tools::connector::mcp::Conn;
use json::Value;
use sdk::ToolCtx;
use sdk::ports::{Clock, Http, Random, Reply};

const MAX_CHARS: usize = 30_000;
const LONGEST_FETCH: usize = 4_000_000;

pub struct Wire<'a> {
    pub http: &'a dyn Http,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
}

impl<'a> Wire<'a> {
    pub fn of(ctx: &'a ToolCtx) -> Wire<'a> {
        Wire {
            http: ctx.http,
            clock: ctx.clock,
            random: ctx.random,
        }
    }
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

pub fn fetched(wire: &Wire, service: &Service, path: &str) -> Result<String, String> {
    if service.kind != Kind::Rest {
        return Err(format!(
            "{} is not a REST service; a watch checks only REST services",
            service.name
        ));
    }
    let url = address(service, path)?;
    let accept = [("Accept", "application/json")];
    let headers = sealed(wire, service, ("GET", &url), &accept)?;
    let reply = wire.http.get(&url, &headers)?;
    match reply.status {
        200..=299 if reply.body.len() <= LONGEST_FETCH => Ok(reply.body),
        200..=299 => Err(format!(
            "{} answered more than {LONGEST_FETCH} bytes; ask for fewer items in the path",
            service.name
        )),
        status => Err(format!(
            "{} answered {status}:\n{}",
            service.name,
            clip(&reply.body)
        )),
    }
}

pub fn sealed(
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

pub fn address(service: &Service, path: &str) -> Result<String, String> {
    let odd = |letter: char| letter.is_whitespace() || letter.is_control();
    if !path.starts_with('/') || path.contains("://") || path.contains(odd) {
        return Err(format!(
            "`{path}` is not a path on {}; start it with / and leave the address of the service out",
            service.name
        ));
    }
    Ok(format!("{}{path}", service.url))
}

pub fn signed(service: &Service, extra: &[(&str, &str)]) -> Result<Vec<(String, String)>, String> {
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
                "{} is not signed in; the person connects it again with /tools",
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

pub fn clip(text: &str) -> String {
    sdk::cut(text, MAX_CHARS, "ask for fewer fields or a smaller page")
}

pub fn answer(reply: &Reply) -> Result<String, String> {
    let text = clip(&reply.body);
    match reply.status {
        200..=299 if text.is_empty() => Ok("(empty answer)".to_string()),
        200..=299 => Ok(text),
        status => Err(format!("the service answered {status}:\n{text}")),
    }
}
