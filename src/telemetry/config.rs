use json::Value;

const LOCAL: [&str; 2] = ["http://localhost", "http://127.0.0.1"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Telemetry {
    pub endpoint: String,
    pub headers: Vec<(String, String)>,
    pub attributes: Vec<(String, String)>,
}

fn texts(entry: &Value, key: &str) -> Result<Vec<(String, String)>, String> {
    let Some(found) = entry.get(key) else {
        return Ok(Vec::new());
    };
    let fields = found.as_object().ok_or_else(|| {
        format!("telemetry.{key} in config.json must be an object of texts; fix it")
    })?;
    let text = |(name, value): &(String, Value)| match value.as_str() {
        Some(text) => Ok((name.clone(), text.to_string())),
        None => Err(format!(
            "telemetry.{key}.{name} in config.json must be a text; fix it"
        )),
    };
    fields.iter().map(text).collect()
}

fn resolved(
    headers: Vec<(String, String)>,
    variable: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<(String, String)>, String> {
    let resolve = |(name, given): (String, String)| match given.strip_prefix('$') {
        None => Ok((name, given)),
        Some(wanted) => variable(wanted)
            .filter(|found| !found.is_empty())
            .map(|found| (name, found))
            .ok_or_else(|| {
                format!("the {wanted} variable for telemetry is not set; set it and start again")
            }),
    };
    headers.into_iter().map(resolve).collect()
}

pub fn settings(
    config: Option<&Value>,
    variable: &dyn Fn(&str) -> Option<String>,
) -> Result<Option<Telemetry>, String> {
    let Some(entry) = config.and_then(|config| config.get("telemetry")) else {
        return Ok(None);
    };
    if *entry == Value::Null {
        return Ok(None);
    }
    let endpoint = entry.get("endpoint").and_then(Value::as_str).unwrap_or("");
    let safe =
        endpoint.starts_with("https://") || LOCAL.iter().any(|local| endpoint.starts_with(local));
    if !safe {
        return Err(format!(
            "telemetry.endpoint is `{endpoint}`; use https:// or a local address such as http://localhost:4318"
        ));
    }
    Ok(Some(Telemetry {
        endpoint: endpoint.trim_end_matches('/').to_string(),
        headers: resolved(texts(entry, "headers")?, variable)?,
        attributes: texts(entry, "attributes")?,
    }))
}

#[cfg(test)]
mod tests {
    use super::{Telemetry, settings};

    fn variable(name: &str) -> Option<String> {
        (name == "DD_API_KEY").then(|| "s3cret".to_string())
    }

    fn read(text: &str) -> Result<Option<Telemetry>, String> {
        settings(Some(&json::parse(text).unwrap()), &variable)
    }

    #[test]
    fn without_a_telemetry_entry_nothing_is_set_up() {
        assert_eq!(read(r#"{"model":"a:b"}"#), Ok(None));
        assert_eq!(read(r#"{"telemetry":null}"#), Ok(None));
        assert_eq!(settings(None, &variable), Ok(None));
    }

    #[test]
    fn the_entry_gives_the_address_the_headers_from_variables_and_the_attributes() {
        let read = read(
            r#"{"telemetry":{"endpoint":"http://localhost:4318/",
            "headers":{"dd-api-key":"$DD_API_KEY","x-team":"payments"},
            "attributes":{"team":"payments","repository":"billing"}}}"#,
        );
        let wanted = Telemetry {
            endpoint: "http://localhost:4318".to_string(),
            headers: vec![
                ("dd-api-key".to_string(), "s3cret".to_string()),
                ("x-team".to_string(), "payments".to_string()),
            ],
            attributes: vec![
                ("team".to_string(), "payments".to_string()),
                ("repository".to_string(), "billing".to_string()),
            ],
        };
        assert_eq!(read, Ok(Some(wanted)));
    }

    #[test]
    fn a_plain_http_address_off_this_machine_or_a_missing_variable_is_refused() {
        let remote = read(r#"{"telemetry":{"endpoint":"http://collector.corp:4318"}}"#);
        assert!(remote.unwrap_err().contains("use https://"));
        assert!(read(r#"{"telemetry":{}}"#).is_err());
        let unset =
            read(r#"{"telemetry":{"endpoint":"https://otel.corp","headers":{"k":"$NOPE"}}}"#);
        assert!(unset.unwrap_err().contains("the NOPE variable"));
        let number =
            read(r#"{"telemetry":{"endpoint":"https://otel.corp","attributes":{"team":3}}}"#);
        assert!(number.unwrap_err().contains("telemetry.attributes.team"));
    }
}
