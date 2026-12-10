use crate::ai_providers::jv::{Jv, parse};
use json::Value;
use sdk::{Block, Event, Frame, Kind, Model, Refusal};

pub const UNDECLARED_OUTPUT_LIMIT: u64 = 8192;
pub const WEB_SEARCH: &str = "WebSearch";
pub const TOOL_SEARCH: &str = "ToolSearch";
const LOADED: &str = "Loaded; call them from now on:\n";
const WAITING: &str = "\n\nNot loaded yet: ";
const SHOWN: usize = 300;

pub fn say(out: &mut Vec<Event>, text: &str) {
    if !text.is_empty() {
        out.push(Event::Text(text.to_string()));
    }
}

pub fn think(out: &mut Vec<Event>, text: &str) {
    if !text.is_empty() {
        out.push(Event::Thinking(text.to_string()));
    }
}

pub fn seal(out: &mut Vec<Event>, payload: Option<String>, origin: Option<&str>) {
    out.push(Event::Seal {
        payload,
        origin: origin.map(str::to_string),
    });
}

pub fn cut(out: &mut Vec<Event>) {
    out.push(Event::Break);
}

pub fn put(out: &mut Vec<Event>, block: Block) {
    out.push(Event::Block(block));
}

pub fn finished(over: &mut bool, out: &mut Vec<Event>) {
    out.push(Event::Done);
    *over = true;
}

pub fn sse_data(frame: &Frame) -> &str {
    match frame {
        Frame::Sse { data, .. } => data,
        _ => "",
    }
}

pub fn call_input(name: &str, text: &str) -> Result<Value, Refusal> {
    if text.trim().is_empty() {
        return Ok(Value::Object(Vec::new()));
    }
    json::parse(text).map_err(|error| {
        Refusal::new(
            Kind::Provider,
            format!("the call to {name} was not valid JSON: {error}"),
        )
    })
}

pub fn data_url(media_type: &str, data: &str) -> String {
    format!("data:{media_type};base64,{data}")
}

pub fn plain_refusal(status: u16, body: &str) -> Refusal {
    let shown: String = body.trim().chars().take(SHOWN).collect();
    let message = if shown.is_empty() {
        format!("provider returned HTTP {status}")
    } else {
        format!("provider returned HTTP {status}: {shown}")
    };
    let kind = match status {
        401 | 403 => Kind::Unauthorized,
        413 => Kind::TooLong,
        429 | 500..=u16::MAX => Kind::Overloaded,
        _ => Kind::Provider,
    };
    Refusal::new(kind, message)
}

pub fn retry_after_ms(headers: &[(String, String)]) -> Option<u64> {
    let found = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("retry-after-ms"))?;
    let millis: f64 = found.1.trim().parse().ok()?;
    (millis.is_finite() && millis >= 0.0).then_some(millis as u64)
}

pub fn output_limit(model: Option<&Model>, body: &Value) -> u64 {
    let declared = model
        .and_then(|found| found.capabilities.as_ref())
        .and_then(|caps| caps.max_output_tokens);
    let Some(declared) = declared else {
        return UNDECLARED_OUTPUT_LIMIT;
    };
    match body.number("max_tokens") {
        Some(asked) if asked >= 0.0 && asked.fract() == 0.0 => declared.min(asked as u64),
        _ => declared,
    }
}

pub fn chosen<'a>(model: Option<&'a Model>, body: &Value) -> Option<&'a sdk::Capabilities> {
    let found = model?;
    let name = body.text("model");
    (found.bare_id() == name.rsplit(':').next().unwrap_or(name))
        .then_some(found.capabilities.as_ref())
        .flatten()
}

pub fn unoffered(caps: Option<&sdk::Capabilities>, effort: &str) -> bool {
    caps.is_some_and(|caps| {
        !caps.reasoning_levels.is_empty() && !caps.reasoning_levels.iter().any(|l| l == effort)
    })
}

fn names_search(tool: &Value) -> bool {
    tool.text("name") == WEB_SEARCH || tool.at("function").text("name") == WEB_SEARCH
}

pub fn native_search(native: &Value, body: &mut Value) {
    if !native.is_object() {
        return;
    }
    let Some(Value::Array(tools)) = body.field_mut("tools") else {
        return;
    };
    let Some(at) = tools.iter().position(names_search) else {
        return;
    };
    let mut replaced = native.clone();
    if let Some(mark) = tools[at].get("cache_control") {
        replaced.set("cache_control", mark.clone());
    }
    tools[at] = replaced;
}

pub fn into_tools(body: &mut Value) {
    let Some(Value::Array(input)) = body.field_mut("input") else {
        return;
    };
    let mut added = Vec::new();
    input.retain(|item| {
        if item.text("type") != "additional_tools" {
            return true;
        }
        added.extend(item.list("tools").iter().cloned());
        false
    });
    if added.is_empty() {
        return;
    }
    match body.field_mut("tools") {
        Some(Value::Array(tools)) => tools.extend(added),
        _ => body.set("tools", Value::Array(added)),
    }
}

pub fn tools_in_conversation(model: &str) -> bool {
    let name = model.rsplit(':').next().unwrap_or("");
    let Some(rest) = name.strip_prefix("gpt-") else {
        return false;
    };
    let version = rest.split('-').next().unwrap_or("");
    let (major, minor) = version.split_once('.').unwrap_or((version, "0"));
    match (digits(major), digits(minor)) {
        (Some(major), Some(minor)) => major > 5 || (major == 5 && minor >= 4),
        _ => false,
    }
}

fn digits(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

pub fn loaded_names(result: &str) -> Vec<String> {
    let Some(shown) = result.strip_prefix(LOADED) else {
        return Vec::new();
    };
    let listed = shown.split(WAITING).next().unwrap_or(shown);
    let Some(Value::Array(tools)) = parse(listed) else {
        return Vec::new();
    };
    tools
        .iter()
        .filter_map(|tool| tool.get("name").and_then(Value::as_str))
        .map(str::to_string)
        .collect()
}

pub fn tool_uses(blocks: &[Block]) -> impl Iterator<Item = (&str, &str, &Value)> {
    blocks.iter().filter_map(|block| match block {
        Block::ToolUse { id, name, input } => Some((id.as_str(), name.as_str(), input)),
        _ => None,
    })
}

pub fn text_of(blocks: &[Block]) -> String {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{loaded_names, plain_refusal, retry_after_ms, tools_in_conversation};
    use sdk::Kind;

    #[test]
    fn tools_join_the_conversation_from_gpt_5_4_on() {
        assert!(tools_in_conversation("openai:gpt-5.4"));
        assert!(tools_in_conversation("gpt-5.6-sol"));
        assert!(tools_in_conversation("gpt-6"));
        assert!(!tools_in_conversation("gpt-5.3-codex"));
        assert!(!tools_in_conversation("gpt-5"));
        assert!(!tools_in_conversation("claude-opus-5"));
        assert!(!tools_in_conversation("gpt-x"));
    }

    #[test]
    fn loaded_tool_names_come_from_the_search_answer() {
        let answer = "Loaded; call them from now on:\n[{\"name\":\"a\"},{\"name\":\"b\"}]\n\nNot loaded yet: c";
        assert_eq!(loaded_names(answer), vec!["a", "b"]);
        assert!(loaded_names("nothing").is_empty());
    }

    #[test]
    fn a_plain_refusal_names_the_status_and_cuts_long_bodies() {
        assert_eq!(plain_refusal(502, "").message, "provider returned HTTP 502");
        assert_eq!(plain_refusal(429, "slow").kind, Kind::Overloaded);
        assert_eq!(plain_refusal(401, "x").kind, Kind::Unauthorized);
        assert_eq!(plain_refusal(413, "x").kind, Kind::TooLong);
        assert_eq!(plain_refusal(400, "x").kind, Kind::Provider);
        assert_eq!(plain_refusal(400, &"a".repeat(400)).message.len(), 28 + 300);
    }

    #[test]
    fn the_wait_the_server_asks_for_is_read_from_its_header() {
        let headers = vec![("Retry-After-Ms".to_string(), " 150 ".to_string())];
        assert_eq!(retry_after_ms(&headers), Some(150));
        assert_eq!(retry_after_ms(&[]), None);
    }
}

#[cfg(test)]
mod shaping_tests {
    use super::{into_tools, native_search, output_limit};
    use crate::ai_providers::jv::Jv;
    use json::Value;
    use sdk::{Capabilities, Model};

    fn parsed(text: &str) -> Value {
        json::parse(text).unwrap_or(Value::Null)
    }

    #[test]
    fn the_function_tool_is_replaced_by_the_providers_own_and_keeps_its_cache_mark() {
        let mut body = parsed(
            r#"{"tools":[{"name":"Read","input_schema":{}},{"name":"WebSearch","input_schema":{},"cache_control":{"type":"ephemeral"}}]}"#,
        );
        native_search(
            &parsed(r#"{"type":"native_search","name":"web_search"}"#),
            &mut body,
        );
        assert_eq!(
            body.at("tools").as_list()[1].to_json(),
            r#"{"type":"native_search","name":"web_search","cache_control":{"type":"ephemeral"}}"#
        );
        let mut functions =
            parsed(r#"{"tools":[{"type":"function","name":"WebSearch","parameters":{}}]}"#);
        native_search(&parsed(r#"{"type":"web_search"}"#), &mut functions);
        assert_eq!(
            functions.at("tools").to_json(),
            r#"[{"type":"web_search"}]"#
        );
        let mut untouched = parsed(r#"{"tools":[{"name":"WebSearch"}]}"#);
        native_search(&Value::Null, &mut untouched);
        assert_eq!(untouched.at("tools").to_json(), r#"[{"name":"WebSearch"}]"#);
    }

    #[test]
    fn tools_added_in_the_conversation_move_back_to_the_list_in_their_order() {
        let mut body = parsed(
            r#"{"tools":[{"name":"Read"}],"input":[{"type":"message"},{"type":"additional_tools","tools":[{"name":"a"}]},{"type":"function_call_output"},{"type":"additional_tools","tools":[{"name":"b"},{"name":"c"}]}]}"#,
        );
        into_tools(&mut body);
        assert_eq!(
            body.at("tools").to_json(),
            r#"[{"name":"Read"},{"name":"a"},{"name":"b"},{"name":"c"}]"#
        );
        assert_eq!(
            body.at("input").to_json(),
            r#"[{"type":"message"},{"type":"function_call_output"}]"#
        );
        let mut chat = parsed(r#"{"messages":[{"role":"user"}]}"#);
        into_tools(&mut chat);
        assert_eq!(chat.to_json(), r#"{"messages":[{"role":"user"}]}"#);
    }

    #[test]
    fn the_output_limit_is_the_smaller_of_the_declared_and_the_asked() {
        let declared = |most: Option<u64>| {
            let mut model = Model::new("p", "m", "m");
            model.capabilities = Some(Capabilities {
                max_output_tokens: most,
                ..Capabilities::default()
            });
            model
        };
        let asked = parsed(r#"{"max_tokens":64000}"#);
        assert_eq!(output_limit(Some(&declared(Some(32_000))), &asked), 32_000);
        assert_eq!(
            output_limit(Some(&declared(Some(32_000))), &parsed("{}")),
            32_000
        );
        assert_eq!(output_limit(Some(&declared(None)), &asked), 8192);
        assert_eq!(output_limit(None, &asked), 8192);
    }
}
