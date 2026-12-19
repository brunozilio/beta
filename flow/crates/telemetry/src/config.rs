const LOCAL: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];
const SAFE: &str = "telemetry.endpoint was refused; use https:// with a host and no user, query or fragment, or a local address such as http://localhost:4318";
const TOKEN: &[u8] = b"!#$%&'*+-.^_`|~";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Telemetry {
    pub endpoint: String,
    pub headers: Vec<(String, String)>,
    pub attributes: Vec<(String, String)>,
}

impl Telemetry {
    pub fn new(
        endpoint: &str,
        headers: Vec<(String, String)>,
        attributes: Vec<(String, String)>,
    ) -> Result<Telemetry, String> {
        if !safe(endpoint) {
            return Err(SAFE.to_string());
        }
        for (name, value) in &headers {
            header(name, value)?;
        }
        Ok(Telemetry {
            endpoint: endpoint.trim_end_matches('/').to_string(),
            headers,
            attributes,
        })
    }
}

fn header(name: &str, value: &str) -> Result<(), String> {
    let named = |byte: u8| byte.is_ascii_alphanumeric() || TOKEN.contains(&byte);
    if name.is_empty() || !name.bytes().all(named) {
        return Err(format!(
            "telemetry.headers has a header named `{}`; a name is letters, digits and !#$%&'*+-.^_`|~ only",
            name.escape_debug()
        ));
    }
    let printable = |letter: char| letter == '\t' || !letter.is_control();
    if !value.chars().all(printable) {
        return Err(format!(
            "telemetry.headers `{name}` has a line break or a control character in its value; remove it"
        ));
    }
    Ok(())
}

fn safe(endpoint: &str) -> bool {
    let lower = endpoint.to_ascii_lowercase();
    match (
        lower.strip_prefix("https://"),
        lower.strip_prefix("http://"),
    ) {
        (Some(rest), _) => host(rest).is_some_and(|host| !host.is_empty()),
        (None, Some(rest)) => host(rest).is_some_and(|host| LOCAL.contains(&host)),
        (None, None) => false,
    }
}

fn host(rest: &str) -> Option<&str> {
    let plain = |letter: char| !letter.is_control() && !letter.is_whitespace();
    if !rest.chars().all(plain) || rest.contains(['?', '#', '@', '\\']) {
        return None;
    }
    let end = rest.find('/').unwrap_or(rest.len());
    let authority = &rest[..end];
    let split = match authority.starts_with('[') {
        true => authority.find(']')? + 1,
        false => authority.find(':').unwrap_or(authority.len()),
    };
    let (host, port) = authority.split_at(split);
    let digits = |given: &str| !given.is_empty() && given.bytes().all(|byte| byte.is_ascii_digit());
    let port_ok = port.is_empty() || port.strip_prefix(':').is_some_and(digits);
    (port_ok && named(host)).then_some(host)
}

fn named(host: &str) -> bool {
    match host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        Some(inside) => {
            let hex = |byte: u8| byte.is_ascii_hexdigit() || byte == b':' || byte == b'.';
            !inside.is_empty() && inside.bytes().all(hex)
        }
        None => {
            let label = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.';
            host.bytes().all(label)
        }
    }
}

#[cfg(test)]
mod tests;
