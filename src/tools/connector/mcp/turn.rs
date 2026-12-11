use super::Conn;
use super::elicit::{Person, answered};
use super::rpc::{object, result_type, string, text, with};
use json::Value;

const MOST_ROUNDS: usize = 8;

fn block(part: &Value) -> String {
    match text(part, "type") {
        "text" => text(part, "text").to_string(),
        "" => "[unknown content left out]".to_string(),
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

impl Conn<'_> {
    pub fn settled(
        &mut self,
        (method, params): (&str, &Value),
        person: &Person,
    ) -> Result<Value, String> {
        let mut asked = params.clone();
        for _ in 0..MOST_ROUNDS {
            let result = self.request(method, asked)?;
            match result_type(&result) {
                "input_required" => {}
                "complete" | "task" => return Ok(result),
                other => {
                    return Err(format!(
                        "{} answered with a result of type {other}, which this program does not know",
                        person.who
                    ));
                }
            }
            let mut extra = Vec::new();
            if let Some(requests) = result.get("inputRequests") {
                extra.push(("inputResponses", answered(person, requests)?));
            }
            if let Some(state) = result.get("requestState") {
                extra.push(("requestState", state.clone()));
            }
            asked = with(params, extra);
        }
        Err(format!(
            "{} kept asking for more input; try the call again",
            person.who
        ))
    }

    pub fn call(
        &mut self,
        tool: &str,
        arguments: Value,
        person: &Person,
    ) -> Result<String, String> {
        let params = object(vec![("name", string(tool)), ("arguments", arguments)]);
        let mut result = self.settled(("tools/call", &params), person)?;
        if result_type(&result) == "task" {
            result = self.awaited(&result, person)?;
        }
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

#[cfg(test)]
mod tests {
    use super::super::tests::{answering, modern};
    use super::*;
    use testkit::Fixed;

    #[test]
    fn a_call_that_needs_input_is_sent_again_with_the_answers_and_the_state_echoed() {
        let http = modern(&[
            r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"input_required","inputRequests":{"login":{"method":"elicitation/create","params":{"message":"GitHub user?","requestedSchema":{"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}}}},"requestState":"blob"}}"#,
            r#"{"jsonrpc":"2.0","id":3,"result":{"resultType":"complete","content":[{"type":"text","text":"hi octocat"}]}}"#,
        ]);
        let front = answering(Some(&[&["octocat"]]));
        let person = Person {
            front: &front,
            clock: &Fixed,
            who: "docs",
        };
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let out = conn.call("greet", object(Vec::new()), &person).unwrap();
        assert_eq!(out, "hi octocat");
        let calls = http.calls.lock().unwrap();
        let retry = &calls[2].2;
        assert!(retry.contains(r#""name":"greet""#));
        assert!(retry.contains(
            r#""inputResponses":{"login":{"action":"accept","content":{"name":"octocat"}}}"#
        ));
        assert!(retry.contains(r#""requestState":"blob""#));
    }

    #[test]
    fn an_unknown_result_type_is_refused() {
        let http = modern(&[r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"later"}}"#]);
        let front = answering(None);
        let person = Person {
            front: &front,
            clock: &Fixed,
            who: "docs",
        };
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let error = conn.call("x", Value::Null, &person).unwrap_err();
        assert!(error.contains("type later"));
    }
}
