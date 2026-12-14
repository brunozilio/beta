const LOCAL: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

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
            return Err(format!(
                "telemetry.endpoint is `{endpoint}`; use https:// or a local address such as http://localhost:4318"
            ));
        }
        Ok(Telemetry {
            endpoint: endpoint.trim_end_matches('/').to_string(),
            headers,
            attributes,
        })
    }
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
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.contains('@') {
        return None;
    }
    let split = match authority.starts_with('[') {
        true => authority.find(']')? + 1,
        false => authority.find(':').unwrap_or(authority.len()),
    };
    let (host, port) = authority.split_at(split);
    let digits = |given: &str| !given.is_empty() && given.bytes().all(|byte| byte.is_ascii_digit());
    let port_ok = port.is_empty() || port.strip_prefix(':').is_some_and(digits);
    port_ok.then_some(host)
}

#[cfg(test)]
mod tests;
