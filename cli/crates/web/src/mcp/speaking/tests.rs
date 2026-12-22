use super::{Spoken, Tools};
use httpd::Request;
use json::Value;

struct One;

impl Tools for One {
    fn all(&self) -> Vec<Value> {
        vec![Value::String("t".to_string())]
    }

    fn call(&self, name: &str, _: &Value) -> Result<Value, String> {
        match name {
            "good" => Ok(Value::Bool(true)),
            _ => Err("no such task".to_string()),
        }
    }
}

fn told(headers: &[(&str, &str)], body: &str) -> Option<(u16, String)> {
    let own = |(name, value): &(&str, &str)| (name.to_string(), value.to_string());
    let request = Request {
        method: "POST".to_string(),
        path: "/mcp".to_string(),
        query: String::new(),
        headers: headers.iter().map(own).collect(),
        body: body.as_bytes().to_vec(),
        peer: std::net::IpAddr::from([127, 0, 0, 1]),
    };
    let answer = match Spoken::read(&request) {
        Ok(spoken) => spoken.answer(&One),
        Err(told) => Some(told),
    };
    answer.map(|(status, told)| (status, told.to_json()))
}

fn modern(method: &str, version: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{{"_meta":{{"io.modelcontextprotocol/protocolVersion":"{version}"}}}}}}"#
    )
}

#[test]
fn an_older_client_begins_with_the_version_it_asks_for() {
    let asked = r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#;
    let (status, said) = told(&[], asked).unwrap();
    assert!(status == 200 && said.contains(r#""protocolVersion":"2025-06-18""#));
    assert!(!said.contains("resultType"));
    let done = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    assert_eq!(told(&[], done), None);
}

#[test]
fn a_current_client_needs_no_session_and_its_headers_must_match() {
    let version = "2026-07-28";
    let headers = [
        ("MCP-Protocol-Version", version),
        ("Mcp-Method", "tools/list"),
    ];
    let (status, said) = told(&headers, &modern("tools/list", version)).unwrap();
    assert!(status == 200 && said.contains(r#""resultType":"complete""#) && said.contains("ttlMs"));
    let (status, said) = told(&headers, &modern("server/discover", version)).unwrap();
    assert!(status == 400 && said.contains("-32020"));
    let (status, said) = told(&[], &modern("tools/list", "1900-01-01")).unwrap();
    assert!(status == 400 && said.contains("-32022") && said.contains(version));
}

#[test]
fn a_refused_tool_is_an_answer_the_model_reads() {
    let call = |name: &str| {
        let body = format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{name}"}}}}"#
        );
        told(&[], &body).unwrap().1
    };
    assert!(call("good").contains(r#""isError":false"#));
    let refused = call("bad");
    assert!(refused.contains("no such task") && refused.contains(r#""isError":true"#));
    assert!(told(&[], "[]").unwrap().1.contains("-32600"));
    assert!(told(&[], "{").unwrap().1.contains("-32700"));
}
