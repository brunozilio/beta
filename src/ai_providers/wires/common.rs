use super::denied::forbidden;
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
        401 => Kind::Unauthorized,
        403 => forbidden(body),
        413 => Kind::TooLong,
        429 | 500..=u16::MAX => Kind::Overloaded,
        _ => Kind::Provider,
    };
    Refusal::new(kind, message)
}

pub fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(found, _)| found.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
}

fn amount(text: &str, scale: f64) -> Option<u64> {
    let given: f64 = text.parse().ok()?;
    (given.is_finite() && given >= 0.0).then_some((given * scale) as u64)
}

pub fn retry_after_ms(headers: &[(String, String)]) -> Option<u64> {
    match header(headers, "retry-after-ms") {
        Some(millis) => amount(millis, 1.0),
        None => amount(header(headers, "retry-after")?, 1000.0),
    }
}

pub fn final_answer(headers: &[(String, String)]) -> bool {
    header(headers, "x-should-retry").is_some_and(|said| said.eq_ignore_ascii_case("false"))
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
mod tests;

#[cfg(test)]
mod shaping_tests;
