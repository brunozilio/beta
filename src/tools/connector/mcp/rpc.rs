use json::Value;

pub const HEADER_MISMATCH: i64 = -32020;
pub const MISSING_CAPABILITY: i64 = -32021;
pub const UNSUPPORTED_VERSION: i64 = -32022;

#[derive(Debug, Clone, PartialEq)]
pub struct Fault {
    pub code: i64,
    pub message: String,
    pub data: Value,
}

impl Fault {
    pub fn said(&self) -> String {
        let reason = match self.message.is_empty() {
            true => "it gave no reason",
            false => &self.message,
        };
        format!("the MCP server refused the request: {reason}")
    }

    pub fn modern(&self) -> bool {
        [HEADER_MISMATCH, MISSING_CAPABILITY, UNSUPPORTED_VERSION].contains(&self.code)
    }
}

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    let owned = |(key, value): (&str, Value)| (key.to_string(), value);
    Value::Object(fields.into_iter().map(owned).collect())
}

pub fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn with(value: &Value, extra: Vec<(&str, Value)>) -> Value {
    let mut fields: Vec<(String, Value)> = value.as_object().unwrap_or_default().to_vec();
    for (key, added) in extra {
        fields.retain(|(name, _)| name != key);
        fields.push((key.to_string(), added));
    }
    Value::Object(fields)
}

pub fn envelope(id: Option<u64>, method: &str, params: Value) -> Value {
    let mut fields = vec![("jsonrpc", string("2.0"))];
    if let Some(id) = id {
        fields.push(("id", Value::Number(id as f64)));
    }
    fields.push(("method", string(method)));
    fields.push(("params", params));
    object(fields)
}

fn fault(error: &Value) -> Fault {
    Fault {
        code: error.get("code").and_then(Value::as_f64).unwrap_or(0.0) as i64,
        message: text(error, "message").to_string(),
        data: error.get("data").cloned().unwrap_or(Value::Null),
    }
}

fn reply(message: &Value, id: u64) -> Option<Result<Value, Fault>> {
    if message.get("method").is_some() {
        return None;
    }
    let got = message.get("id").and_then(Value::as_f64)?;
    if got != id as f64 {
        return None;
    }
    if let Some(error) = message.get("error") {
        return Some(Err(fault(error)));
    }
    Some(Ok(message.get("result").cloned().unwrap_or(Value::Null)))
}

pub fn messages(text: &str) -> Vec<Value> {
    let payloads: Vec<&str> = match text.trim_start().starts_with('{') {
        true => vec![text.trim()],
        false => text
            .lines()
            .filter_map(|line| line.strip_prefix("data:"))
            .map(str::trim)
            .collect(),
    };
    payloads
        .into_iter()
        .filter_map(|payload| json::parse(payload).ok())
        .collect()
}

pub fn answer(text: &str, id: u64) -> Option<Result<Value, Fault>> {
    messages(text).iter().find_map(|message| reply(message, id))
}

pub fn result_type(result: &Value) -> &str {
    match text(result, "resultType") {
        "" => "complete",
        kind => kind,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_found_by_its_id_among_notifications_in_a_stream() {
        let stream = "data: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\ndata: {\"jsonrpc\":\"2.0\",\"id\":7,\"result\":{\"ok\":true}}\n";
        let found = answer(stream, 7).unwrap().unwrap();
        assert_eq!(found.get("ok"), Some(&Value::Bool(true)));
        assert!(answer(stream, 8).is_none());
        let refused = r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32022,"message":"Unsupported protocol version"}}"#;
        let fault = answer(refused, 1).unwrap().unwrap_err();
        assert!(fault.modern() && fault.said().contains("Unsupported protocol version"));
    }

    #[test]
    fn a_result_without_a_type_is_complete_and_extra_fields_replace_their_namesakes() {
        assert_eq!(result_type(&Value::Null), "complete");
        let task = json::parse(r#"{"resultType":"task"}"#).unwrap();
        assert_eq!(result_type(&task), "task");
        let params = json::parse(r#"{"name":"a","requestState":"old"}"#).unwrap();
        let next = with(&params, vec![("requestState", string("new"))]);
        assert_eq!(next.to_json(), r#"{"name":"a","requestState":"new"}"#);
    }
}
