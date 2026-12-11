use json::Value;
use sdk::ports::{Head, Http};

const PROTOCOL: &str = "2025-06-18";
const SESSION: &str = "mcp-session-id";
const MAX_PAGES: usize = 20;

pub struct Conn<'a> {
    http: &'a dyn Http,
    url: &'a str,
    headers: &'a [(String, String)],
    session: Option<String>,
    next: u64,
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    let owned = |(key, value): (&str, Value)| (key.to_string(), value);
    Value::Object(fields.into_iter().map(owned).collect())
}

fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

fn envelope(id: Option<u64>, method: &str, params: Value) -> Value {
    let mut fields = vec![("jsonrpc", string("2.0"))];
    if let Some(id) = id {
        fields.push(("id", Value::Number(id as f64)));
    }
    fields.push(("method", string(method)));
    fields.push(("params", params));
    object(fields)
}

fn reply(message: &Value, id: u64) -> Option<Result<Value, String>> {
    if message.get("method").is_some() {
        return None;
    }
    let got = message.get("id").and_then(Value::as_f64)?;
    if got != id as f64 {
        return None;
    }
    if let Some(error) = message.get("error") {
        let text = error.get("message").and_then(Value::as_str);
        return Some(Err(format!(
            "the MCP server refused the request: {}",
            text.unwrap_or("it gave no reason")
        )));
    }
    Some(Ok(message.get("result").cloned().unwrap_or(Value::Null)))
}

fn payloads(text: &str) -> Vec<&str> {
    if text.trim_start().starts_with('{') {
        return vec![text.trim()];
    }
    let data = text.lines().filter_map(|line| line.strip_prefix("data:"));
    data.map(str::trim).collect()
}

fn answer(text: &str, id: u64) -> Result<Value, String> {
    for payload in payloads(text) {
        let found = json::parse(payload)
            .ok()
            .and_then(|message| reply(&message, id));
        if let Some(result) = found {
            return result;
        }
    }
    Err("the MCP server sent no answer; check that the url is its MCP address".to_string())
}

fn refusal(status: u16, body: &str) -> String {
    match status {
        401 | 403 => format!(
            "the MCP server refused the credentials ({status}); check the token variable of this connector"
        ),
        _ => format!("the MCP server answered {status}: {}", body.trim()),
    }
}

impl<'a> Conn<'a> {
    pub fn open(
        http: &'a dyn Http,
        url: &'a str,
        headers: &'a [(String, String)],
    ) -> Result<Conn<'a>, String> {
        let mut conn = Conn {
            http,
            url,
            headers,
            session: None,
            next: 1,
        };
        let client = object(vec![
            ("name", string(sys::brand::name())),
            ("version", string("0.1.0")),
        ]);
        let params = object(vec![
            ("protocolVersion", string(PROTOCOL)),
            ("capabilities", object(Vec::new())),
            ("clientInfo", client),
        ]);
        conn.request("initialize", params)?;
        let ready = envelope(None, "notifications/initialized", object(Vec::new()));
        conn.post(&ready.to_json())?;
        Ok(conn)
    }

    fn sent(&self) -> Vec<(String, String)> {
        let pair = |name: &str, value: &str| (name.to_string(), value.to_string());
        let mut headers = vec![
            pair("Content-Type", "application/json"),
            pair("Accept", "application/json, text/event-stream"),
        ];
        headers.extend(self.headers.iter().cloned());
        if let Some(session) = &self.session {
            headers.push(pair(SESSION, session));
        }
        headers
    }

    fn post(&mut self, body: &str) -> Result<String, String> {
        let mut raw: Vec<u8> = Vec::new();
        let mut collect = |_: &Head, bytes: &[u8]| {
            raw.extend_from_slice(bytes);
            true
        };
        let head = self
            .http
            .stream(self.url, &self.sent(), body, &mut collect)?;
        let text = String::from_utf8_lossy(&raw).into_owned();
        if !(200..300).contains(&head.status) {
            return Err(refusal(head.status, &text));
        }
        let session = |(name, _): &&(String, String)| name.eq_ignore_ascii_case(SESSION);
        if let Some((_, value)) = head.headers.iter().find(session) {
            self.session = Some(value.clone());
        }
        Ok(text)
    }

    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        let text = self.post(&envelope(Some(id), method, params).to_json())?;
        answer(&text, id)
    }

    pub fn tools(&mut self) -> Result<Vec<Value>, String> {
        let mut tools = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let params = match &cursor {
                Some(next) => object(vec![("cursor", string(next))]),
                None => object(Vec::new()),
            };
            let page = self.request("tools/list", params)?;
            let listed = page.get("tools").and_then(Value::as_array);
            tools.extend(listed.unwrap_or_default().iter().cloned());
            cursor = page
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(str::to_string);
            if cursor.is_none() {
                break;
            }
        }
        Ok(tools)
    }

    pub fn call(&mut self, tool: &str, arguments: Value) -> Result<String, String> {
        let params = object(vec![("name", string(tool)), ("arguments", arguments)]);
        let result = self.request("tools/call", params)?;
        let text = text_of(&result);
        if result.get("isError") == Some(&Value::Bool(true)) {
            return Err(match text.is_empty() {
                true => format!("{tool} failed without a message"),
                false => text,
            });
        }
        Ok(text)
    }
}

fn block(part: &Value) -> String {
    let kind = part
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    match kind {
        "text" => part
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        other => format!("[{other} content left out]"),
    }
}

fn text_of(result: &Value) -> String {
    let content = result.get("content").and_then(Value::as_array);
    let parts: Vec<String> = content.unwrap_or_default().iter().map(block).collect();
    match result.get("structuredContent") {
        Some(structured) if parts.is_empty() => structured.to_json(),
        _ => parts.join("\n"),
    }
}

pub fn described(tool: &Value) -> String {
    let text = |key: &str| tool.get(key).and_then(Value::as_str).unwrap_or("");
    let schema = tool.get("inputSchema").map(Value::to_json);
    format!(
        "- {}: {}\n  arguments: {}",
        text("name"),
        text("description").lines().next().unwrap_or(""),
        schema.unwrap_or_else(|| "{}".to_string())
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::ScriptedHttp;

    const READY: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18"}}"#;

    fn server(answers: &[(u16, &str)]) -> ScriptedHttp {
        let http = ScriptedHttp::default();
        http.says(200, READY, &[("Mcp-Session-Id", "s-1")]);
        http.says(202, "", &[]);
        for (status, body) in answers {
            http.says(*status, body, &[]);
        }
        http
    }

    #[test]
    fn opening_shakes_hands_and_carries_the_session_and_the_credentials_after() {
        let http = server(&[(200, r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[]}}"#)]);
        let token = vec![("Authorization".to_string(), "Bearer t".to_string())];
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &token).unwrap();
        assert!(conn.tools().unwrap().is_empty());
        let calls = http.calls.lock().unwrap();
        assert!(calls[0].2.contains(r#""method":"initialize""#));
        assert!(calls[1].2.contains("notifications/initialized"));
        assert!(!calls[0].1.iter().any(|(name, _)| name == SESSION));
        for call in &calls[1..] {
            assert!(call.1.contains(&(SESSION.to_string(), "s-1".to_string())));
            assert!(call.1.contains(&token[0]));
        }
    }

    #[test]
    fn tools_are_read_page_by_page_and_described_with_their_arguments() {
        let first = r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"get_issue","description":"Read an issue.\nMore.","inputSchema":{"type":"object"}}],"nextCursor":"c2"}}"#;
        let second = r#"{"jsonrpc":"2.0","id":3,"result":{"tools":[{"name":"search"}]}}"#;
        let http = server(&[(200, first), (200, second)]);
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let tools = conn.tools().unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!(
            described(&tools[0]),
            "- get_issue: Read an issue.\n  arguments: {\"type\":\"object\"}"
        );
        assert!(http.calls.lock().unwrap()[3].2.contains(r#""cursor":"c2""#));
    }

    #[test]
    fn a_call_returns_the_text_from_an_event_stream_and_an_error_result_is_an_error() {
        let stream = "event: message\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"content\":[{\"type\":\"text\",\"text\":\"ABC-1: fix\"},{\"type\":\"image\"}]}}\n\n";
        let failed = r#"{"jsonrpc":"2.0","id":3,"result":{"isError":true,"content":[{"type":"text","text":"no such issue"}]}}"#;
        let http = server(&[(200, stream), (200, failed)]);
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let args = json::parse(r#"{"key":"ABC-1"}"#).unwrap();
        let out = conn.call("get_issue", args.clone()).unwrap();
        assert_eq!(out, "ABC-1: fix\n[image content left out]");
        assert_eq!(conn.call("get_issue", args).unwrap_err(), "no such issue");
        let calls = http.calls.lock().unwrap();
        assert!(calls[2].2.contains(r#""arguments":{"key":"ABC-1"}"#));
    }

    #[test]
    fn refusals_say_what_to_check() {
        let http = ScriptedHttp::default();
        http.says(401, "", &[]);
        let denied = Conn::open(&http, "https://mcp.test/mcp", &[])
            .err()
            .unwrap();
        assert!(denied.contains("token variable"));
        let http = ScriptedHttp::default();
        http.says(200, "<html>hello</html>", &[]);
        let page = Conn::open(&http, "https://mcp.test/mcp", &[])
            .err()
            .unwrap();
        assert!(page.contains("sent no answer"));
        let http = server(&[(
            200,
            r#"{"jsonrpc":"2.0","id":2,"error":{"message":"unknown tool"}}"#,
        )]);
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let unknown = conn.call("nope", Value::Null).unwrap_err();
        assert!(unknown.contains("unknown tool"));
    }
}
