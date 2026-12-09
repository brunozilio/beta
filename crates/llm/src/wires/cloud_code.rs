use super::common::{cut, finished, put, say, seal, sse_data, think};
use super::{Step, fail};
use crate::jv::{Jv, Jx, parse};
use crate::{arr, obj};
use json::Value;
use sdk::{
    Block, Event, Frame, Image, Kind, Message, Modal, Refusal, Role, StopReason, ToolSpec, Turn,
    Usage,
};

pub const ORIGIN: &str = "cloud_code";
pub const SKIP_SIGNATURE: &str = "skip_thought_signature_validator";
const REFUSED: [&str; 6] = [
    "SAFETY",
    "RECITATION",
    "BLOCKLIST",
    "PROHIBITED_CONTENT",
    "SPII",
    "IMAGE_SAFETY",
];

pub fn level(effort: &str) -> &str {
    if effort == "low" || effort == "medium" {
        effort
    } else {
        "high"
    }
}

fn clean(schema: &Value) -> Value {
    match schema {
        Value::Array(items) => Value::Array(items.iter().map(clean).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(key, _)| !key.starts_with('$'))
                .map(|(key, value)| (key.clone(), clean(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn declaration(tool: &ToolSpec) -> Value {
    let mut schema = match clean(&tool.schema) {
        cleaned if cleaned.is_object() => cleaned,
        _ => Value::Object(Vec::new()),
    };
    schema.set("type", "object".jx());
    let empty = schema
        .at("properties")
        .as_object()
        .is_none_or(<[_]>::is_empty);
    if empty {
        let placeholder = obj! {
            "_placeholder" => obj! { "type" => "boolean", "description" => "Placeholder. Always pass true." },
        };
        schema.set("properties", placeholder);
    }
    obj! { "name" => &tool.name, "description" => &tool.description, "parametersJsonSchema" => schema }
}

fn inline(image: &Image) -> Value {
    obj! { "inlineData" => obj! { "mimeType" => &image.media_type, "data" => &image.data } }
}

fn answer(id: &str, content: &str, is_error: bool, names: &[(String, String)]) -> Value {
    let name = names
        .iter()
        .find(|(known, _)| known == id)
        .map_or("unknown", |(_, name)| name.as_str());
    let response = if is_error {
        obj! { "error" => content }
    } else {
        obj! { "output" => content }
    };
    obj! { "functionResponse" => obj! { "id" => id, "name" => name, "response" => response } }
}

fn user(message: &Message, names: &[(String, String)]) -> Vec<Value> {
    let mut parts = Vec::new();
    for block in &message.blocks {
        match block {
            Block::Text(text) | Block::Reminder(text) if !text.is_empty() => {
                parts.push(obj! { "text" => text });
            }
            Block::Image(image) => parts.push(inline(image)),
            Block::ToolResult {
                id,
                content,
                is_error,
                images,
            } => {
                parts.push(answer(id, content, *is_error, names));
                parts.extend(images.iter().flatten().map(inline));
            }
            _ => {}
        }
    }
    parts
}

pub fn is_server_tool(part: &Value) -> bool {
    part.at("toolCall").is_object() || part.at("toolResponse").is_object()
}

fn model(message: &Message) -> Vec<Value> {
    let mut parts = Vec::new();
    let mut pending: Option<String> = None;
    let mut called = false;
    for block in &message.blocks {
        match block {
            Block::Thinking {
                text,
                payload,
                origin,
            } if origin.as_deref() == Some(ORIGIN) => {
                if text.is_empty() {
                    pending = payload.clone();
                } else {
                    let signature = payload.as_deref().unwrap_or(SKIP_SIGNATURE);
                    parts.push(
                        obj! { "thought" => true, "text" => text, "thoughtSignature" => signature },
                    );
                }
            }
            Block::Text(text) if !text.is_empty() => {
                let mut part = obj! { "text" => text };
                if let Some(signature) = pending.take() {
                    part.set("thoughtSignature", signature.jx());
                }
                parts.push(part);
            }
            Block::Native { origin, item } if origin == ORIGIN => parts.push(item.clone()),
            Block::ToolUse { id, name, input } => {
                let call = obj! { "id" => id, "name" => name, "args" => input.clone() };
                let mut part = obj! { "functionCall" => call };
                match pending.take() {
                    Some(signature) => part.set("thoughtSignature", signature.jx()),
                    None if !called => part.set("thoughtSignature", SKIP_SIGNATURE.jx()),
                    None => {}
                }
                called = true;
                parts.push(part);
            }
            _ => {}
        }
    }
    parts
}

fn contents(messages: &[Message]) -> Vec<Value> {
    let names: Vec<(String, String)> = messages
        .iter()
        .flat_map(|message| &message.blocks)
        .filter_map(|block| match block {
            Block::ToolUse { id, name, .. } => Some((id.clone(), name.clone())),
            _ => None,
        })
        .collect();
    let mut listed: Vec<(&str, Vec<Value>)> = messages
        .iter()
        .map(|message| match message.role {
            Role::User => ("user", user(message, &names)),
            Role::Assistant => ("model", model(message)),
        })
        .filter(|(_, parts)| !parts.is_empty())
        .collect();
    if listed.last().is_none_or(|(role, _)| *role != "user") {
        listed.push(("user", vec![obj! { "text" => "Continue." }]));
    }
    listed
        .into_iter()
        .map(|(role, parts)| obj! { "role" => role, "parts" => parts })
        .collect()
}

pub fn body(turn: &Turn, request_id: &str) -> Value {
    let thinking = obj! { "includeThoughts" => true, "thinkingLevel" => level(&turn.effort) };
    let mut inner = obj! {
        "contents" => contents(&turn.messages),
        "generationConfig" => obj! { "maxOutputTokens" => turn.max_tokens, "thinkingConfig" => thinking },
        "sessionId" => &turn.conversation,
    };
    if !turn.system.trim().is_empty() {
        let instruction =
            obj! { "role" => "user", "parts" => arr![obj! { "text" => &turn.system }] };
        inner.set("systemInstruction", instruction);
    }
    if !turn.tools.is_empty() {
        let declared: Vec<Value> = turn.tools.iter().map(declaration).collect();
        inner.set("tools", arr![obj! { "functionDeclarations" => declared }]);
    }
    obj! { "model" => &turn.model, "project" => "", "requestId" => request_id, "request" => inner }
}

#[derive(Default)]
pub struct Fold {
    pub over: bool,
    text_open: bool,
    thinking_open: bool,
    signature: Option<String>,
    calls: u64,
    response: String,
    model: String,
    queries: Vec<String>,
    sources: Vec<String>,
    open: Vec<String>,
    searches: u64,
    finish: Option<String>,
}

fn close_text(fold: &mut Fold, out: &mut Vec<Event>) {
    if fold.text_open {
        cut(out);
    }
    fold.text_open = false;
}

fn close_thinking(fold: &mut Fold, out: &mut Vec<Event>) {
    let signature = fold.signature.take();
    if fold.thinking_open {
        seal(out, signature, Some(ORIGIN));
        cut(out);
    } else if let Some(signature) = signature {
        put(out, signature_block(signature));
    }
    fold.thinking_open = false;
}

fn signature_block(signature: String) -> Block {
    Block::Thinking {
        text: String::new(),
        payload: Some(signature),
        origin: Some(ORIGIN.to_string()),
    }
}

fn call(fold: &mut Fold, given: &Value, out: &mut Vec<Event>) {
    close_text(fold, out);
    close_thinking(fold, out);
    fold.calls += 1;
    let name = given.text("name").to_string();
    let id = match given.text("id") {
        "" => format!(
            "call_{}_{}",
            or_else(&fold.response, "cloud_code"),
            fold.calls
        ),
        known => known.to_string(),
    };
    let input = if given.at("args").is_object() {
        given.at("args").clone()
    } else {
        Value::Object(Vec::new())
    };
    out.push(Event::ToolInput {
        name: name.clone(),
        piece: input.to_json(),
    });
    put(out, Block::ToolUse { id, name, input });
}

fn or_else<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.is_empty() { fallback } else { value }
}

fn asked(fold: &mut Fold, queries: &Value) {
    for query in queries.as_list() {
        let text = query.as_text();
        if !text.trim().is_empty() && !fold.queries.iter().any(|known| known == text) {
            fold.queries.push(text.to_string());
        }
    }
}

fn per_prompt(model: &str) -> bool {
    model
        .strip_prefix("models/")
        .unwrap_or(model)
        .starts_with("gemini-2")
}

fn billed(fold: &mut Fold, out: &mut Vec<Event>) {
    let unsourced = per_prompt(&fold.model) && fold.sources.is_empty();
    let searches = if unsourced {
        0
    } else {
        fold.queries.len() as u64
    };
    if searches != fold.searches {
        out.push(Event::Usage(Usage {
            searches: Some(searches),
            ..Usage::default()
        }));
    }
    fold.searches = searches;
}

fn search_id(fold: &Fold, at: usize) -> String {
    format!("search_{}_{at}", or_else(&fold.response, ORIGIN))
}

fn server_tool(fold: &mut Fold, given: &Value, out: &mut Vec<Event>) {
    close_text(fold, out);
    close_thinking(fold, out);
    put(
        out,
        Block::Native {
            origin: ORIGIN.to_string(),
            item: given.clone(),
        },
    );
    let called = given.at("toolCall");
    if called.text("toolType") != "GOOGLE_SEARCH_WEB" {
        return;
    }
    let queries = called.at("args").at("queries");
    asked(fold, queries);
    let id = match called.text("id") {
        "" => search_id(fold, fold.open.len() + 1),
        known => known.to_string(),
    };
    fold.open.push(id.clone());
    let query: Vec<&str> = queries.as_list().iter().map(Value::as_text).collect();
    out.push(Event::Searching {
        id,
        query: query.join("; "),
    });
}

fn grounding(fold: &mut Fold, metadata: &Value) {
    asked(fold, metadata.at("webSearchQueries"));
    for chunk in metadata.list("groundingChunks") {
        let web = chunk.at("web");
        if web.text("uri").is_empty() {
            continue;
        }
        let source = format!("{}\n{}", web.text("title"), web.text("uri"));
        if !fold.sources.contains(&source) {
            fold.sources.push(source);
        }
    }
}

fn searched(fold: &mut Fold, out: &mut Vec<Event>) {
    if !fold.queries.is_empty() && fold.open.is_empty() {
        let id = search_id(fold, 1);
        fold.open = vec![id.clone()];
        out.push(Event::Searching {
            id,
            query: fold.queries.join("; "),
        });
    }
    for id in &fold.open {
        out.push(Event::Searched {
            id: id.clone(),
            found: fold.sources.join("\n\n"),
        });
    }
}

fn part(fold: &mut Fold, given: &Value, out: &mut Vec<Event>) {
    if is_server_tool(given) {
        return server_tool(fold, given, out);
    }
    let signature = Some(given.text("thoughtSignature"))
        .filter(|found| !found.is_empty())
        .map(str::to_string);
    if given.at("thought") == &Value::Bool(true) {
        close_text(fold, out);
        let text = given.text("text");
        if !text.is_empty() {
            fold.thinking_open = true;
        }
        think(out, text);
        if signature.is_some() {
            fold.signature = signature;
        }
        return;
    }
    if let Some(signature) = signature {
        close_text(fold, out);
        close_thinking(fold, out);
        put(out, signature_block(signature));
    }
    if given.at("functionCall").is_object() {
        call(fold, given.at("functionCall"), out);
    } else if !given.text("text").is_empty() {
        close_thinking(fold, out);
        fold.text_open = true;
        say(out, given.text("text"));
    }
}

fn modal_of<'a>(found: &'a mut Vec<(String, Modal)>, name: &str) -> &'a mut Modal {
    if let Some(at) = found.iter().position(|(known, _)| known == name) {
        return &mut found[at].1;
    }
    found.push((name.to_string(), Modal::default()));
    let last = found.len() - 1;
    &mut found[last].1
}

fn by_modality(metadata: &Value) -> Vec<(String, Modal)> {
    let mut found: Vec<(String, Modal)> = Vec::new();
    for (key, apply) in [
        ("promptTokensDetails", 0),
        ("cacheTokensDetails", 1),
        ("candidatesTokensDetails", 2),
    ] {
        for detail in metadata.list(key) {
            let name = detail.text("modality").to_lowercase();
            if ["", "text", "modality_unspecified"].contains(&name.as_str()) {
                continue;
            }
            let tokens = detail.count("tokenCount");
            let modal = modal_of(&mut found, &name);
            match apply {
                0 => modal.input += tokens,
                1 => {
                    modal.cache_read += tokens;
                    modal.input = modal.input.saturating_sub(tokens);
                }
                _ => modal.output += tokens,
            }
        }
    }
    found
}

fn usage(metadata: &Value, out: &mut Vec<Event>) {
    let read = |key: &str| metadata.number(key).unwrap_or(0.0).max(0.0) as u64;
    let cached = read("cachedContentTokenCount");
    out.push(Event::Usage(Usage {
        input: Some(read("promptTokenCount").saturating_sub(cached)),
        output: Some(read("candidatesTokenCount") + read("thoughtsTokenCount")),
        cache_read: Some(cached),
        cache_write: Some(0),
        modalities: by_modality(metadata),
        ..Usage::default()
    }));
}

pub fn step(fold: &mut Fold, frame: &Frame, out: &mut Vec<Event>) -> Step {
    let Some(parsed) = parse(sse_data(frame)).filter(Value::is_object) else {
        return Ok(());
    };
    let chunk = if parsed.at("response").is_object() {
        parsed.at("response")
    } else {
        &parsed
    };
    if chunk.at("error").is_object() {
        let found = error(0, chunk.at("error"));
        return fail(found.kind, found.message);
    }
    if !chunk.text("modelVersion").is_empty() {
        fold.model = chunk.text("modelVersion").to_string();
        out.push(Event::Served(fold.model.clone()));
    }
    if !chunk.text("responseId").is_empty() {
        fold.response = chunk.text("responseId").to_string();
    }
    if chunk.at("usageMetadata").is_object() {
        usage(chunk.at("usageMetadata"), out);
    }
    let Some(candidate) = chunk.list("candidates").first() else {
        return Ok(());
    };
    for each in candidate.at("content").list("parts") {
        part(fold, each, out);
    }
    if candidate.at("groundingMetadata").is_object() {
        grounding(fold, candidate.at("groundingMetadata"));
    }
    billed(fold, out);
    if !candidate.text("finishReason").is_empty() {
        fold.finish = Some(candidate.text("finishReason").to_string());
    }
    Ok(())
}

pub fn end(fold: &mut Fold, out: &mut Vec<Event>) -> Step {
    let Some(reason) = fold.finish.clone() else {
        return fail(Kind::Network, "the answer stopped before it was complete");
    };
    close_thinking(fold, out);
    close_text(fold, out);
    searched(fold, out);
    if reason == "MALFORMED_FUNCTION_CALL" || reason == "UNEXPECTED_TOOL_CALL" {
        return fail(Kind::Provider, format!("the model ended with {reason}"));
    }
    let stop = if reason == "MAX_TOKENS" {
        StopReason::MaxTokens
    } else if REFUSED.contains(&reason.as_str()) {
        StopReason::Refusal
    } else if fold.calls > 0 {
        StopReason::ToolUse
    } else {
        StopReason::EndTurn
    };
    out.push(Event::Stop(stop));
    finished(&mut fold.over, out);
    Ok(())
}

pub fn error(status: u16, given: &Value) -> Refusal {
    let message = given
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("the provider refused the turn");
    let kind = given.text("status");
    let code = if status == 0 {
        given.count("code")
    } else {
        u64::from(status)
    };
    let lower = message.to_lowercase();
    let too_long = [
        "token count",
        "too long",
        "exceeds the maximum number of tokens",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase));
    if too_long {
        return Refusal::new(Kind::TooLong, message);
    }
    if code == 401 || code == 403 || kind == "UNAUTHENTICATED" || kind == "PERMISSION_DENIED" {
        return Refusal::new(Kind::Unauthorized, message);
    }
    let busy = ["RESOURCE_EXHAUSTED", "UNAVAILABLE", "INTERNAL"].contains(&kind);
    if code == 429 || (500..=599).contains(&code) || busy {
        return Refusal::new(Kind::Overloaded, message);
    }
    let shown = if code == 0 {
        message.to_string()
    } else {
        format!("HTTP {code}: {message}")
    };
    Refusal::new(Kind::Provider, shown)
}

pub fn classify(status: u16, text: &str) -> Refusal {
    let value = parse(text).unwrap_or(Value::Object(Vec::new()));
    let found = match &value {
        Value::Array(items)
            if items
                .first()
                .is_some_and(|first| first.at("error").is_object()) =>
        {
            items[0].at("error")
        }
        other => other.at("error"),
    };
    if found.is_object() {
        return error(status, found);
    }
    error(status, &obj! { "message" => text.trim() })
}

#[cfg(test)]
mod tests {
    use super::super::Wire;
    use super::super::testing::{
        Delta, assistant, both, call, datas, result, run, text, thought, turn, user,
    };
    use super::{ORIGIN, SKIP_SIGNATURE, body, classify, level};
    use crate::jv::Jv;
    use json::Value;
    use sdk::{Block, Frame, Image, Kind, Message, Refusal, StopReason, ToolSpec, Turn};

    fn wrapped(parts: &str, finish: Option<&str>) -> Frame {
        let finish = finish.map_or(String::new(), |reason| {
            format!(r#","finishReason":"{reason}""#)
        });
        let data = format!(
            r#"{{"response":{{"candidates":[{{"content":{{"role":"model","parts":{parts}}}{finish}}}],"modelVersion":"gemini-3.8-flash","responseId":"r1"}}}}"#
        );
        Frame::Sse {
            event: String::new(),
            data,
        }
    }

    #[test]
    fn thoughts_then_text_stream_as_they_arrive() {
        let last = r#"{"response":{"candidates":[{"content":{"parts":[{"text":"42."}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":120,"cachedContentTokenCount":20,"candidatesTokenCount":7,"thoughtsTokenCount":3}}}"#;
        let mut frames = vec![
            wrapped(r#"[{"thought":true,"text":"hm"}]"#, None),
            wrapped(r#"[{"text":"It is "}]"#, None),
        ];
        frames.extend(datas(&[last]));
        let folded = both(Wire::CloudCode, &frames);
        assert_eq!(
            folded.deltas,
            vec![
                Delta::Thinking("hm".into()),
                Delta::Text("It is ".into()),
                Delta::Text("42.".into())
            ]
        );
        assert_eq!(folded.stop, StopReason::EndTurn);
        assert_eq!(
            folded.blocks,
            vec![thought("hm", None, Some(ORIGIN)), text("It is 42.")]
        );
        let usage = &folded.usage;
        assert_eq!(
            (
                usage.input,
                usage.output,
                usage.cache_read,
                usage.cache_write,
                usage.searches
            ),
            (100, 10, 20, 0, 0)
        );
        assert_eq!(folded.served.as_deref(), Some("gemini-3.8-flash"));
    }

    #[test]
    fn a_signed_call_keeps_its_signature_just_before_it() {
        let parts = r#"[{"functionCall":{"name":"Read","args":{"file_path":"a"}},"thoughtSignature":"sig-1"},{"functionCall":{"id":"own","name":"Read","args":{"file_path":"b"}}}]"#;
        let folded = both(Wire::CloudCode, &[wrapped(parts, Some("STOP"))]);
        assert_eq!(folded.stop, StopReason::ToolUse);
        assert_eq!(
            folded.blocks,
            vec![
                thought("", Some("sig-1"), Some(ORIGIN)),
                call("call_r1_1", "Read", r#"{"file_path":"a"}"#),
                call("own", "Read", r#"{"file_path":"b"}"#),
            ]
        );
        assert_eq!(
            folded.deltas[0],
            Delta::ToolInput("Read".into(), r#"{"file_path":"a"}"#.into())
        );
    }

    #[test]
    fn signed_thinking_that_arrives_in_pieces_stays_one_block() {
        let folded = both(
            Wire::CloudCode,
            &[
                wrapped(r#"[{"thought":true,"text":"plan"}]"#, None),
                wrapped(
                    r#"[{"thought":true,"text":"","thoughtSignature":"other-sig"},{"text":"Done."}]"#,
                    Some("STOP"),
                ),
            ],
        );
        assert_eq!(
            folded.blocks,
            vec![
                thought("plan", Some("other-sig"), Some(ORIGIN)),
                text("Done.")
            ]
        );
    }

    #[test]
    fn a_stream_cut_before_its_finish_is_a_network_failure() {
        let folded = run(Wire::CloudCode, &[wrapped(r#"[{"text":"half"}]"#, None)]);
        assert_eq!(folded.error.map(|e| e.kind), Some(Kind::Network));
    }

    #[test]
    fn stops_and_errors_are_classified() {
        assert_eq!(
            run(
                Wire::CloudCode,
                &[wrapped(r#"[{"text":"a"}]"#, Some("MAX_TOKENS"))]
            )
            .stop,
            StopReason::MaxTokens
        );
        assert_eq!(
            run(Wire::CloudCode, &[wrapped("[]", Some("SAFETY"))]).stop,
            StopReason::Refusal
        );
        let malformed = run(
            Wire::CloudCode,
            &[wrapped("[]", Some("MALFORMED_FUNCTION_CALL"))],
        );
        assert_eq!(malformed.error.map(|e| e.kind), Some(Kind::Provider));
        let busy = r#"{"error":{"code":429,"message":"quota","status":"RESOURCE_EXHAUSTED"}}"#;
        assert_eq!(
            run(Wire::CloudCode, &datas(&[busy])).error,
            Some(Refusal::new(Kind::Overloaded, "quota"))
        );
        let counted = r#"{"message":"The input token count (2000000) exceeds the maximum number of tokens allowed"}"#;
        assert_eq!(classify(400, counted).kind, Kind::TooLong);
        assert_eq!(
            classify(403, r#"{"error":{"message":"no"}}"#).kind,
            Kind::Unauthorized
        );
        assert_eq!(
            classify(404, r#"{"error":{"message":"gone"}}"#),
            Refusal::new(Kind::Provider, "HTTP 404: gone")
        );
        let exhausted = r#"{"error":{"code":429,"message":"Resource has been exhausted","status":"RESOURCE_EXHAUSTED"}}"#;
        assert_eq!(classify(429, exhausted).kind, Kind::Overloaded);
        let listed =
            r#"[{"error":{"code":400,"message":"Unknown model.","status":"INVALID_ARGUMENT"}}]"#;
        assert_eq!(
            classify(400, listed),
            Refusal::new(Kind::Provider, "HTTP 400: Unknown model.")
        );
        let bad = r#"{"error":{"code":401,"message":"bad","status":"UNAUTHENTICATED"}}"#;
        assert_eq!(classify(401, bad).kind, Kind::Unauthorized);
    }

    fn asked(messages: Vec<Message>, tools: Vec<ToolSpec>) -> Turn {
        Turn {
            model: "gemini-3.8-flash-high".to_string(),
            system: "Be terse.".to_string(),
            messages,
            tools,
            effort: "medium".to_string(),
            max_tokens: 8192,
            ..turn()
        }
    }

    fn read(schema: &str) -> ToolSpec {
        ToolSpec {
            name: "Read".to_string(),
            description: "Reads".to_string(),
            schema: json::parse(schema).unwrap_or(Value::Null),
        }
    }

    const FILE_SCHEMA: &str =
        r#"{"$schema":"x","type":"object","properties":{"file_path":{"type":"string"}}}"#;

    #[test]
    fn a_first_turn_carries_the_system_prompt_the_tools_and_the_envelope() {
        let sent = body(
            &asked(
                vec![user(vec![text("What is in a.txt?")])],
                vec![read(FILE_SCHEMA)],
            ),
            "00000000-0000-4000-8000-000000000009",
        );
        assert_eq!(
            (sent.text("model"), sent.text("project")),
            ("gemini-3.8-flash-high", "")
        );
        assert_eq!(
            sent.text("requestId"),
            "00000000-0000-4000-8000-000000000009"
        );
        let inner = sent.at("request");
        assert_eq!(
            inner.at("systemInstruction").to_json(),
            r#"{"role":"user","parts":[{"text":"Be terse."}]}"#
        );
        assert_eq!(
            inner.at("contents").to_json(),
            r#"[{"role":"user","parts":[{"text":"What is in a.txt?"}]}]"#
        );
        let declared = &inner.at("tools").as_list()[0].list("functionDeclarations")[0];
        let schema = declared.at("parametersJsonSchema").clone();
        assert_eq!(declared.text("name"), "Read");
        assert_eq!(
            schema.at("properties").at("file_path").text("type"),
            "string"
        );
        assert!(schema.get("$schema").is_none());
        assert!(inner.get("toolConfig").is_none());
        assert_eq!(
            inner.at("generationConfig").to_json(),
            r#"{"maxOutputTokens":8192,"thinkingConfig":{"includeThoughts":true,"thinkingLevel":"medium"}}"#
        );
        assert_eq!(
            inner.text("sessionId"),
            "00000000-0000-4000-8000-000000000001"
        );
    }

    #[test]
    fn calls_and_results_are_paired_by_id_and_name() {
        let messages = vec![
            user(vec![text("Read a")]),
            assistant(vec![
                thought("plan", None, Some(ORIGIN)),
                text("Reading."),
                call("t1", "Read", r#"{"file_path":"a"}"#),
                call("t2", "Read", r#"{"file_path":"b"}"#),
            ]),
            user(vec![
                result("t1", "pineapple", false),
                result("t2", "missing", true),
            ]),
        ];
        let sent = body(&asked(messages, vec![read(FILE_SCHEMA)]), "id");
        let contents = sent.at("request").at("contents").as_list().to_vec();
        let skip = SKIP_SIGNATURE;
        let model = format!(
            r#"{{"role":"model","parts":[{{"thought":true,"text":"plan","thoughtSignature":"{skip}"}},{{"text":"Reading."}},{{"functionCall":{{"id":"t1","name":"Read","args":{{"file_path":"a"}}}},"thoughtSignature":"{skip}"}},{{"functionCall":{{"id":"t2","name":"Read","args":{{"file_path":"b"}}}}}}]}}"#
        );
        assert_eq!(contents[1].to_json(), model);
        assert_eq!(
            contents[2].at("parts").to_json(),
            r#"[{"functionResponse":{"id":"t1","name":"Read","response":{"output":"pineapple"}}},{"functionResponse":{"id":"t2","name":"Read","response":{"error":"missing"}}}]"#
        );
    }

    #[test]
    fn a_kept_signature_goes_back_on_the_part_it_came_with_and_foreign_reasoning_stays_out() {
        let kept = asked(
            vec![
                user(vec![text("Read a")]),
                assistant(vec![
                    thought("", Some("sig-1"), Some(ORIGIN)),
                    call("t1", "Read", "{}"),
                ]),
                user(vec![text("go on")]),
            ],
            Vec::new(),
        );
        let parts = body(&kept, "id").at("request").at("contents").as_list()[1]
            .at("parts")
            .to_json();
        assert_eq!(
            parts,
            r#"[{"functionCall":{"id":"t1","name":"Read","args":{}},"thoughtSignature":"sig-1"}]"#
        );
        let foreign = asked(
            vec![
                user(vec![text("hi")]),
                assistant(vec![thought("elsewhere", Some("s"), None), text("hello")]),
            ],
            Vec::new(),
        );
        let contents = body(&foreign, "id").at("request").at("contents").as_list()[1..]
            .iter()
            .map(Value::to_json)
            .collect::<Vec<_>>();
        assert_eq!(
            contents,
            vec![
                r#"{"role":"model","parts":[{"text":"hello"}]}"#,
                r#"{"role":"user","parts":[{"text":"Continue."}]}"#
            ]
        );
    }

    #[test]
    fn the_effort_is_the_thinking_level_the_protocol_names() {
        let levels: Vec<&str> = ["low", "medium", "high", "xhigh", "max"]
            .into_iter()
            .map(level)
            .collect();
        assert_eq!(levels, vec!["low", "medium", "high", "high", "high"]);
    }

    #[test]
    fn a_tool_without_parameters_gets_a_placeholder_and_images_go_inline() {
        let image = Block::Image(Image {
            media_type: "image/png".to_string(),
            data: "aGk=".to_string(),
        });
        let sent = body(
            &asked(
                vec![user(vec![image, text("Color?")])],
                vec![read(r#"{"type":"object"}"#)],
            ),
            "id",
        );
        let inner = sent.at("request");
        let tools = inner.at("tools").to_json();
        assert!(tools.contains(r#""_placeholder":{"type":"boolean""#));
        assert_eq!(
            inner.at("contents").as_list()[0].at("parts").to_json(),
            r#"[{"inlineData":{"mimeType":"image/png","data":"aGk="}},{"text":"Color?"}]"#
        );
    }
}
