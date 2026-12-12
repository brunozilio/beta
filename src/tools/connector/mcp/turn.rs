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
mod tests;
