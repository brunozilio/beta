use super::common::{
    TOOL_SEARCH, call_input, cut, data_url, finished, loaded_names, put, say, seal, sse_data, think,
};
use super::{Step, fail};
use crate::jv::{Jv, Jx, parse};
use crate::{arr, obj};
use json::Value;
use sdk::{
    Block, Event, Frame, Image, Kind, Message, Refusal, Role, StopReason, ToolSpec, Turn, Usage,
};

pub const ORIGIN: &str = "OpenAi";

pub fn tool(spec: &ToolSpec) -> Value {
    obj! {
        "type" => "function",
        "name" => &spec.name,
        "description" => &spec.description,
        "parameters" => spec.schema.clone(),
        "strict" => false,
    }
}

#[derive(Default)]
struct Loaded {
    after: Vec<(String, Vec<Value>)>,
    names: Vec<String>,
}

fn loaded(turn: &Turn) -> Loaded {
    let blocks: Vec<&Block> = turn.messages.iter().flat_map(|m| &m.blocks).collect();
    let searches: Vec<&str> = blocks
        .iter()
        .filter_map(|block| match block {
            Block::ToolUse { id, name, .. } if name == TOOL_SEARCH => Some(id.as_str()),
            _ => None,
        })
        .collect();
    let mut found = Loaded::default();
    for block in blocks {
        let Block::ToolResult {
            id,
            content,
            is_error: false,
            images: None,
        } = block
        else {
            continue;
        };
        if !searches.contains(&id.as_str()) {
            continue;
        }
        let tools = load_tools(turn, content, &mut found.names);
        if !tools.is_empty() {
            found.after.push((id.clone(), tools));
        }
    }
    found
}

fn load_tools(turn: &Turn, content: &str, names: &mut Vec<String>) -> Vec<Value> {
    let mut tools = Vec::new();
    for name in loaded_names(content) {
        let Some(spec) = turn.tools.iter().find(|spec| spec.name == name) else {
            continue;
        };
        if !names.contains(&spec.name) {
            names.push(spec.name.clone());
            tools.push(tool(spec));
        }
    }
    tools
}

fn input_image(image: &Image) -> Value {
    obj! { "type" => "input_image", "image_url" => data_url(&image.media_type, &image.data), "detail" => "auto" }
}

fn error_text(content: &str, is_error: bool) -> String {
    if is_error {
        format!("Error: {content}")
    } else {
        content.to_string()
    }
}

fn items(message: &Message, found: &Loaded) -> Vec<Value> {
    let mut out = Vec::new();
    let mut text = String::new();
    for block in &message.blocks {
        match block {
            Block::Text(piece) => text.push_str(piece),
            Block::Reminder(piece) if text.is_empty() => text.push_str(piece),
            Block::Reminder(piece) => text.push_str(&format!("\n\n{piece}")),
            Block::Thinking {
                origin, payload, ..
            } if origin.as_deref() != Some(ORIGIN) || payload.is_none() => {}
            Block::Native { origin, .. } if origin != ORIGIN => {}
            _ => {
                flush(message.role, &mut text, &mut out);
                out.extend(item(block, found));
            }
        }
    }
    flush(message.role, &mut text, &mut out);
    out
}

fn flush(role: Role, text: &mut String, out: &mut Vec<Value>) {
    if text.is_empty() {
        return;
    }
    let (role, kind) = match role {
        Role::User => ("user", "input_text"),
        Role::Assistant => ("assistant", "output_text"),
    };
    let content = arr![obj! { "type" => kind, "text" => std::mem::take(text) }];
    out.push(obj! { "type" => "message", "role" => role, "content" => content });
}

fn item(block: &Block, found: &Loaded) -> Vec<Value> {
    match block {
        Block::Image(image) => vec![
            obj! { "type" => "message", "role" => "user", "content" => arr![input_image(image)] },
        ],
        Block::Thinking { payload, .. } => vec![
            obj! { "type" => "reasoning", "summary" => Vec::<Value>::new(), "encrypted_content" => payload.clone() },
        ],
        Block::Native { item, .. } => vec![item.clone()],
        Block::ToolUse { id, name, input } => vec![
            obj! { "type" => "function_call", "call_id" => id, "name" => name, "arguments" => input.to_json() },
        ],
        Block::ToolResult {
            id,
            content,
            is_error,
            images,
        } => tool_output(id, content, *is_error, images, found),
        Block::Text(_) | Block::Reminder(_) => Vec::new(),
    }
}

fn tool_output(
    id: &str,
    content: &str,
    is_error: bool,
    images: &Option<Vec<Image>>,
    found: &Loaded,
) -> Vec<Value> {
    let shown = error_text(content, is_error);
    if let Some(images) = images {
        let mut output = vec![obj! { "type" => "input_text", "text" => shown }];
        output.extend(images.iter().map(input_image));
        return vec![
            obj! { "type" => "function_call_output", "call_id" => id, "output" => output },
        ];
    }
    let mut out =
        vec![obj! { "type" => "function_call_output", "call_id" => id, "output" => shown }];
    if let Some((_, tools)) = found.after.iter().find(|(known, _)| known == id) {
        out.push(
            obj! { "type" => "additional_tools", "role" => "developer", "tools" => tools.clone() },
        );
    }
    out
}

pub fn collapsed(effort: &str) -> &str {
    if effort == "low" || effort == "medium" {
        effort
    } else {
        "high"
    }
}

pub fn body(turn: &Turn) -> Value {
    let found = loaded(turn);
    let mut sent = obj! {
        "model" => &turn.model,
        "instructions" => &turn.system,
        "input" => turn.messages.iter().flat_map(|m| items(m, &found)).collect::<Vec<_>>(),
        "reasoning" => obj! { "effort" => collapsed(&turn.effort), "summary" => "auto" },
        "store" => false,
        "stream" => true,
        "include" => arr!["reasoning.encrypted_content"],
    };
    if !turn.tools.is_empty() {
        let tools = turn
            .tools
            .iter()
            .filter(|spec| !found.names.contains(&spec.name))
            .map(tool)
            .collect::<Vec<_>>();
        sent.set("tools", Value::Array(tools));
        sent.set("tool_choice", "auto".jx());
        sent.set("parallel_tool_calls", true.jx());
    }
    sent
}

pub fn failure(error: &Value) -> Refusal {
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("the response failed");
    let code = error
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or_else(|| error.text("type"));
    let kind = match code {
        "rate_limit_exceeded" | "usage_limit_reached" | "server_error" | "server_is_overloaded" => {
            Kind::Overloaded
        }
        "context_length_exceeded" => Kind::TooLong,
        "invalid_api_key" | "token_expired" => Kind::Unauthorized,
        _ => Kind::Provider,
    };
    Refusal::new(kind, message)
}

fn fail_with<T>(error: &Value) -> Step<T> {
    let found = failure(error);
    fail(found.kind, found.message)
}

#[derive(Default)]
pub struct Fold {
    pub over: bool,
    finals: Vec<String>,
    said: bool,
    text_since: bool,
    thought: bool,
    thought_since: bool,
    any: bool,
    called: bool,
    searches: u64,
    seen: Vec<String>,
    calling: Option<String>,
    stop: Option<StopReason>,
}

fn final_text(fold: &mut Fold, text: &str) {
    if !text.is_empty() && !fold.finals.iter().any(|known| known == text) {
        fold.finals.push(text.to_string());
    }
}

fn message_item(fold: &mut Fold, item: &Value, out: &mut Vec<Event>) {
    let text: String = item
        .list("content")
        .iter()
        .map(|part| match part.text("type") {
            "output_text" => part.text("text"),
            "refusal" => part.text("refusal"),
            _ => "",
        })
        .collect();
    if !text.is_empty() && !fold.text_since {
        say(out, &text);
        fold.said = true;
    }
    if !text.is_empty() {
        cut(out);
    }
    fold.text_since = false;
}

fn reasoning_item(fold: &mut Fold, item: &Value, out: &mut Vec<Event>) {
    let summary: Vec<&str> = item
        .list("summary")
        .iter()
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect();
    let encrypted = item
        .get("encrypted_content")
        .and_then(Value::as_str)
        .map(str::to_string);
    if fold.thought_since {
        seal(out, encrypted, Some(ORIGIN));
        cut(out);
    } else {
        put(
            out,
            Block::Thinking {
                text: summary.join("\n\n"),
                payload: encrypted,
                origin: Some(ORIGIN.to_string()),
            },
        );
    }
    fold.thought_since = false;
    fold.thought = false;
    fold.any = true;
}

fn search_item(fold: &mut Fold, item: &Value, out: &mut Vec<Event>) {
    let id = item.text("id").to_string();
    let action = item.at("action");
    let query = action
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or_else(|| action.text("url"));
    out.push(Event::Searching {
        id: id.clone(),
        query: query.to_string(),
    });
    out.push(Event::Searched {
        id,
        found: item.text("status").to_string(),
    });
    fold.searches += 1;
    out.push(Event::Usage(Usage {
        searches: Some(fold.searches),
        ..Usage::default()
    }));
    put(
        out,
        Block::Native {
            origin: ORIGIN.to_string(),
            item: item.clone(),
        },
    );
    fold.any = true;
}

fn call_item(fold: &mut Fold, item: &Value, out: &mut Vec<Event>) -> Step {
    let name = item.text("name").to_string();
    let input = call_input(&name, item.text("arguments"))?;
    let id = match item.text("call_id") {
        "" => item.text("id"),
        call => call,
    };
    put(
        out,
        Block::ToolUse {
            id: id.to_string(),
            name,
            input,
        },
    );
    fold.called = true;
    fold.any = true;
    Ok(())
}

fn output_item(fold: &mut Fold, item: &Value, out: &mut Vec<Event>) -> Step {
    if !item.is_object() {
        return Ok(());
    }
    let id = match item.text("id") {
        "" => item.to_json(),
        known => known.to_string(),
    };
    if fold.seen.contains(&id) {
        return Ok(());
    }
    fold.seen.push(id);
    match item.text("type") {
        "message" => message_item(fold, item, out),
        "reasoning" => reasoning_item(fold, item, out),
        "web_search_call" => search_item(fold, item, out),
        "function_call" => call_item(fold, item, out)?,
        _ => {}
    }
    Ok(())
}

fn usage(fold: &Fold, given: &Value, out: &mut Vec<Event>) {
    let details = given.at("input_tokens_details");
    let cached = details.count("cached_tokens");
    let written = details.count("cache_write_tokens");
    let tiers = details.at("cache_write_tokens_details");
    let cache_writes = match (
        tiers.number("ttl_30m_tokens"),
        tiers.number("ttl_12h_tokens"),
    ) {
        (Some(short), Some(long)) => Some(sdk::CacheWrites {
            short: short.max(0.0) as u64,
            long: long.max(0.0) as u64,
        }),
        _ => None,
    };
    let input = given.number("input_tokens").unwrap_or(0.0).max(0.0) as u64;
    out.push(Event::Usage(Usage {
        input: Some(input.saturating_sub(cached + written)),
        output: Some(given.number("output_tokens").unwrap_or(0.0).max(0.0) as u64),
        cache_read: Some(cached),
        cache_write: Some(written),
        cache_writes,
        searches: Some(fold.searches),
        modalities: Vec::new(),
    }));
}

fn completed(fold: &mut Fold, response: &Value, out: &mut Vec<Event>) -> Step {
    if response.at("error").is_object() {
        return fail_with(response.at("error"));
    }
    if ["failed", "cancelled", "incomplete"].contains(&response.text("status")) {
        return fail(Kind::Provider, "the response did not complete");
    }
    for each in response.list("output") {
        output_item(fold, each, out)?;
    }
    usage(fold, response.at("usage"), out);
    conclude(fold, out)
}

fn conclude(fold: &mut Fold, out: &mut Vec<Event>) -> Step {
    if !fold.said && !fold.finals.is_empty() {
        say(out, &fold.finals.join(""));
        fold.said = true;
    }
    if !fold.said && !fold.any {
        return fail(Kind::Provider, "empty_response");
    }
    if let Some(reason) = fold.stop {
        out.push(Event::Stop(reason));
    } else if fold.called {
        out.push(Event::Stop(StopReason::ToolUse));
    }
    finished(&mut fold.over, out);
    Ok(())
}

fn text_delta(fold: &mut Fold, event: &Value, out: &mut Vec<Event>) {
    let piece = event.text("delta");
    say(out, piece);
    if !piece.is_empty() {
        fold.said = true;
        fold.text_since = true;
    }
}

fn argument_delta(fold: &Fold, event: &Value, out: &mut Vec<Event>) {
    let piece = event.text("delta");
    if let (Some(name), false) = (&fold.calling, piece.is_empty()) {
        out.push(Event::ToolInput {
            name: name.clone(),
            piece: piece.to_string(),
        });
    }
}

fn summary_delta(fold: &mut Fold, event: &Value, out: &mut Vec<Event>) {
    fold.thought = true;
    if !event.text("delta").is_empty() {
        fold.thought_since = true;
    }
    think(out, event.text("delta"));
}

pub fn step(fold: &mut Fold, frame: &Frame, out: &mut Vec<Event>) -> Step {
    let Some(event) = parse(sse_data(frame)).filter(Value::is_object) else {
        return Ok(());
    };
    match event.text("type") {
        "response.output_text.delta" | "response.refusal.delta" => text_delta(fold, &event, out),
        "response.output_text.done" => final_text(fold, event.text("text")),
        "response.refusal.done" => final_text(fold, event.text("refusal")),
        "response.content_part.done" => {
            let part = event.at("part");
            let text = if part.text("type") == "refusal" {
                part.text("refusal")
            } else {
                part.text("text")
            };
            final_text(fold, text);
        }
        "response.reasoning_summary_part.added" if fold.thought => think(out, "\n\n"),
        "response.reasoning_summary_text.delta" => summary_delta(fold, &event, out),
        "response.output_item.added" => {
            if event.at("item").text("type") == "function_call" {
                fold.calling = Some(event.at("item").text("name").to_string());
            }
        }
        "response.function_call_arguments.delta" => argument_delta(fold, &event, out),
        "response.output_item.done" => output_item(fold, event.at("item"), out)?,
        "response.completed" | "response.done" => completed(fold, event.at("response"), out)?,
        "response.incomplete" => {
            usage(fold, event.at("response").at("usage"), out);
            fold.stop = Some(StopReason::MaxTokens);
            conclude(fold, out)?;
        }
        "response.failed" => return fail_with(event.at("response").at("error")),
        "error" => return fail_with(&event),
        _ => {}
    }
    Ok(())
}

pub fn end() -> Step {
    fail(Kind::Network, "the answer stopped before it was complete")
}

pub fn classify(status: u16, text: &str) -> Refusal {
    let parsed = parse(text);
    let error = parsed.as_ref().map(|value| {
        if value.at("error").is_object() {
            value.at("error")
        } else {
            value
        }
    });
    if status == 401 || status == 403 {
        return Refusal::new(Kind::Unauthorized, text);
    }
    let overloaded = status == 429 || status >= 500;
    if let Some(error) =
        error.filter(|error| error.get("message").is_some_and(|m| m.as_str().is_some()))
    {
        let found = failure(error);
        return if found.kind == Kind::Provider && overloaded {
            Refusal::new(Kind::Overloaded, found.message)
        } else {
            found
        };
    }
    if overloaded {
        return Refusal::new(Kind::Overloaded, format!("HTTP {status}"));
    }
    Refusal::new(Kind::Provider, format!("HTTP {status}: {text}"))
}

pub fn cache_key(body: &mut Value, key: Option<&str>) {
    if let Some(key) = key {
        body.set("prompt_cache_key", key.jx());
    }
}

#[cfg(test)]
mod tests {
    use super::super::Wire;
    use super::super::testing::{
        Delta, assistant, both, call, datas, fixture, result, run, shot, sse_frames, text, thought,
        turn, user,
    };
    use super::{ORIGIN, body, classify};
    use crate::jv::Jv;
    use json::Value;
    use sdk::{Block, Kind, Refusal, StopReason, ToolSpec, Turn};

    fn read() -> ToolSpec {
        let schema = json::parse(r#"{"type":"object"}"#).unwrap_or(Value::Null);
        ToolSpec {
            name: "Read".to_string(),
            description: "Reads".to_string(),
            schema,
        }
    }

    #[test]
    fn a_recorded_answer_folds_into_reasoning_text_and_a_call() {
        let folded = both(
            Wire::Responses,
            &sse_frames(fixture("responses_tool_use.sse")),
        );
        assert_eq!(folded.stop, StopReason::ToolUse);
        assert_eq!(
            folded.blocks,
            vec![
                thought("Look first.", Some("gAAAA"), Some(ORIGIN)),
                text("Let me look."),
                call("call_1", "Read", r#"{"file_path":"src/main.rs"}"#),
            ]
        );
        assert_eq!(
            folded.deltas,
            vec![
                Delta::Thinking("Look first.".into()),
                Delta::Text("Let me ".into()),
                Delta::Text("look.".into()),
                Delta::ToolInput("Read".into(), r#"{"file_path":"src/main.rs"}"#.into()),
            ]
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
            (12, 87, 4000, 0, 0)
        );
    }

    #[test]
    fn an_answer_cut_before_completion_is_a_network_error() {
        let frames = sse_frames(fixture("responses_tool_use.sse"));
        assert_eq!(
            run(Wire::Responses, &frames[..frames.len() - 1])
                .error
                .map(|e| e.kind),
            Some(Kind::Network)
        );
    }

    #[test]
    fn text_only_given_at_completion_is_still_shown() {
        let done = r#"{"type":"response.completed","response":{"status":"completed","output":[{"id":"m","type":"message","content":[{"type":"output_text","text":"Done."}]}]}}"#;
        let folded = run(Wire::Responses, &datas(&[done]));
        assert_eq!(folded.blocks, vec![text("Done.")]);
        assert_eq!(folded.deltas, vec![Delta::Text("Done.".into())]);
    }

    #[test]
    fn a_cut_off_answer_stops_at_max_tokens() {
        let folded = run(
            Wire::Responses,
            &datas(&[
                r#"{"type":"response.output_text.delta","delta":"Half"}"#,
                r#"{"type":"response.incomplete","response":{"usage":{"input_tokens":5,"output_tokens":9}}}"#,
            ]),
        );
        assert_eq!(
            (folded.stop, folded.blocks),
            (StopReason::MaxTokens, vec![text("Half")])
        );
    }

    #[test]
    fn failures_say_what_kind_of_failure_it_was() {
        let failed = |code: &str| {
            let event = format!(
                r#"{{"type":"response.failed","response":{{"error":{{"code":"{code}","message":"m"}}}}}}"#
            );
            run(Wire::Responses, &datas(&[&event]))
                .error
                .map(|e| e.kind)
        };
        assert_eq!(failed("rate_limit_exceeded"), Some(Kind::Overloaded));
        assert_eq!(failed("context_length_exceeded"), Some(Kind::TooLong));
        assert_eq!(failed("invalid_api_key"), Some(Kind::Unauthorized));
        assert_eq!(failed("other"), Some(Kind::Provider));
        let empty = run(
            Wire::Responses,
            &datas(&[r#"{"type":"response.completed","response":{"status":"completed"}}"#]),
        );
        assert_eq!(
            empty.error,
            Some(Refusal::new(Kind::Provider, "empty_response"))
        );
    }

    #[test]
    fn done_only_events_and_the_final_output_fold_without_duplicates() {
        let folded = run(
            Wire::Responses,
            &datas(&[
                r#"{"type":"response.output_text.done","text":"done-only"}"#,
                r#"{"type":"response.done","response":{"output":[],"usage":{"input_tokens":12,"output_tokens":2}}}"#,
            ]),
        );
        assert_eq!(
            (folded.deltas, folded.blocks),
            (
                vec![Delta::Text("done-only".into())],
                vec![text("done-only")]
            )
        );
        let item = r#"{"id":"fc1","type":"function_call","call_id":"call1","name":"Read","arguments":"{}"}"#;
        let once = format!(r#"{{"type":"response.output_item.done","item":{item}}}"#);
        let twice = format!(
            r#"{{"type":"response.completed","response":{{"output":[{item}],"usage":{{}}}}}}"#
        );
        let folded = run(Wire::Responses, &datas(&[&once, &twice]));
        let calls = folded
            .blocks
            .iter()
            .filter(|block| matches!(block, Block::ToolUse { .. }))
            .count();
        assert_eq!(calls, 1);
    }

    #[test]
    fn a_web_search_call_is_kept_whole_and_shown_as_a_search() {
        let folded = both(
            Wire::Responses,
            &datas(&[
                r#"{"type":"response.output_item.done","item":{"type":"web_search_call","id":"ws_1","status":"completed","action":{"type":"search","query":"rust 2026"}}}"#,
                r#"{"type":"response.completed","response":{"status":"completed","usage":{"input_tokens":3,"output_tokens":2}}}"#,
            ]),
        );
        assert!(
            matches!(&folded.blocks[0], Block::Native { origin, item } if origin == ORIGIN && item.text("id") == "ws_1")
        );
        assert_eq!(folded.usage.searches, 1);
        assert_eq!(
            folded.deltas,
            vec![
                Delta::Searching("ws_1".into(), "rust 2026".into()),
                Delta::Searched("ws_1".into(), "completed".into())
            ]
        );
    }

    #[test]
    fn reasoning_summaries_stream_apart_as_they_are_kept() {
        let folded = run(
            Wire::Responses,
            &datas(&[
                r#"{"type":"response.reasoning_summary_part.added","summary_index":0}"#,
                r#"{"type":"response.reasoning_summary_text.delta","summary_index":0,"delta":"**Plan**"}"#,
                r#"{"type":"response.reasoning_summary_part.added","summary_index":1}"#,
                r#"{"type":"response.reasoning_summary_text.delta","summary_index":1,"delta":"**Design**"}"#,
            ]),
        );
        assert_eq!(folded.said(true), "**Plan**\n\n**Design**");
    }

    #[test]
    fn refusals_say_what_kind_they_are() {
        assert_eq!(
            classify(401, r#"{"detail":"Unauthorized"}"#).kind,
            Kind::Unauthorized
        );
        let limit = r#"{"error":{"type":"usage_limit_reached","message":"The usage limit has been reached"}}"#;
        assert_eq!(
            classify(429, limit),
            Refusal::new(Kind::Overloaded, "The usage limit has been reached")
        );
        assert_eq!(
            classify(500, r#"{"error":{"message":"boom"}}"#),
            Refusal::new(Kind::Overloaded, "boom")
        );
        assert_eq!(
            classify(400, "nope"),
            Refusal::new(Kind::Provider, "HTTP 400: nope")
        );
        let failed = r#"{"type":"response.failed","response":{"error":{"code":"context_length_exceeded","message":"too long"}}}"#;
        assert_eq!(
            run(Wire::Responses, &datas(&[failed])).error,
            Some(Refusal::new(Kind::TooLong, "too long"))
        );
    }

    #[test]
    fn the_transcript_is_translated_into_items() {
        let sent = body(&Turn {
            model: "gpt-x".to_string(),
            system: "Be brief.".to_string(),
            effort: "max".to_string(),
            messages: vec![
                user(vec![text("Read a")]),
                assistant(vec![
                    thought("plan", Some("enc"), Some(ORIGIN)),
                    text("Reading."),
                    call("c1", "Read", r#"{"file_path":"a"}"#),
                ]),
                user(vec![result("c1", "gone", true)]),
            ],
            tools: vec![read()],
            ..turn()
        });
        assert_eq!(sent.text("instructions"), "Be brief.");
        assert_eq!(sent.at("store"), &Value::Bool(false));
        assert_eq!(sent.at("reasoning").text("effort"), "high");
        assert_eq!(
            sent.list("tools")[0].at("parameters").text("type"),
            "object"
        );
        let input = sent.list("input");
        assert_eq!(
            input[0].to_json(),
            r#"{"type":"message","role":"user","content":[{"type":"input_text","text":"Read a"}]}"#
        );
        assert_eq!(input[1].text("encrypted_content"), "enc");
        assert_eq!(input[2].list("content")[0].text("type"), "output_text");
        assert_eq!(
            input[3].to_json(),
            r#"{"type":"function_call","call_id":"c1","name":"Read","arguments":"{\"file_path\":\"a\"}"}"#
        );
        assert_eq!(
            input[4].to_json(),
            r#"{"type":"function_call_output","call_id":"c1","output":"Error: gone"}"#
        );
        assert!(sent.get("max_output_tokens").is_none() && sent.get("prompt_cache_key").is_none());
    }

    #[test]
    fn only_its_own_reasoning_and_searches_go_back() {
        let native = |origin: &str, item: &str| Block::Native {
            origin: origin.to_string(),
            item: json::parse(item).unwrap_or(Value::Null),
        };
        let call1 = r#"{"type":"web_search_call","id":"ws_1","status":"completed"}"#;
        let messages = vec![assistant(vec![
            native(ORIGIN, call1),
            native("Anthropic", r#"{"type":"x"}"#),
            text("Found it."),
        ])];
        let sent = body(&Turn { messages, ..turn() });
        assert_eq!(
            sent.at("input").to_json(),
            format!(
                r#"[{call1},{{"type":"message","role":"assistant","content":[{{"type":"output_text","text":"Found it."}}]}}]"#
            )
        );
        let reasoned = |payload: Option<&str>, origin: Option<&str>| {
            let messages = vec![
                user(vec![text("q")]),
                assistant(vec![
                    thought("private", payload, origin),
                    text("Visible answer"),
                ]),
                user(vec![text("go")]),
            ];
            body(&Turn { messages, ..turn() }).to_json()
        };
        assert!(reasoned(Some("OWN-ENCRYPTED"), Some(ORIGIN)).contains("OWN-ENCRYPTED"));
        assert!(!reasoned(Some("FOREIGN"), Some("other")).contains("FOREIGN"));
        assert!(!reasoned(Some("UNKNOWN"), None).contains("UNKNOWN"));
    }

    #[test]
    fn an_image_in_a_tool_result_is_sent_visually() {
        let messages = vec![
            user(vec![text("inspect")]),
            assistant(vec![call("r", "Read", "{}")]),
            user(vec![shot("r", "shot")]),
        ];
        let sent = body(&Turn { messages, ..turn() });
        let output = sent
            .list("input")
            .iter()
            .find(|item| item.text("type") == "function_call_output")
            .map(|item| item.at("output").clone())
            .unwrap_or(Value::Null);
        assert_eq!(output.as_list()[1].text("type"), "input_image");
        assert_eq!(
            output.as_list()[1].text("image_url"),
            format!("data:image/png;base64,{}", super::super::testing::PIXEL)
        );
    }

    fn found(names: &[&str]) -> String {
        let tools: Vec<String> = names
            .iter()
            .map(|name| format!(r#"{{"name":"{name}","description":"","parameters":{{}}}}"#))
            .collect();
        format!("Loaded; call them from now on:\n[{}]", tools.join(","))
    }

    fn spec(name: &str) -> ToolSpec {
        ToolSpec {
            name: name.to_string(),
            description: format!("{name} does it"),
            schema: json::parse(r#"{"type":"object"}"#).unwrap_or(Value::Null),
        }
    }

    #[test]
    fn a_tool_a_search_loaded_joins_the_conversation_where_it_was_loaded_and_leaves_the_tools_list()
    {
        let info = "mcp__jira__atlassianUserInfo";
        let sent = body(&Turn {
            model: "gpt-5.6-sol".to_string(),
            messages: vec![
                user(vec![text("who am I")]),
                assistant(vec![
                    call("s1", "ToolSearch", r#"{"query":"x"}"#),
                    call("s2", "ToolSearch", r#"{"query":"y"}"#),
                    call("r1", "Read", "{}"),
                ]),
                user(vec![
                    result("s1", &found(&[info, "mcp__other__gone"]), false),
                    result("s2", &found(&[info]), false),
                    result("r1", &found(&["Read"]), false),
                ]),
            ],
            tools: vec![spec("Read"), spec("ToolSearch"), spec(info)],
            ..turn()
        });
        let names: Vec<&str> = sent
            .list("tools")
            .iter()
            .map(|tool| tool.text("name"))
            .collect();
        assert_eq!(names, vec!["Read", "ToolSearch"]);
        let input = sent.list("input");
        let at = input.iter().position(|item| {
            item.text("call_id") == "s1" && item.text("type") == "function_call_output"
        });
        let added = format!(
            r#"{{"type":"additional_tools","role":"developer","tools":[{{"type":"function","name":"{info}","description":"{info} does it","parameters":{{"type":"object"}},"strict":false}}]}}"#
        );
        assert_eq!(at.map(|at| input[at + 1].to_json()), Some(added));
        assert_eq!(
            input
                .iter()
                .filter(|item| item.text("type") == "additional_tools")
                .count(),
            1
        );
    }

    #[test]
    fn a_tool_whose_search_failed_stays_declared() {
        let messages = vec![
            user(vec![text("go")]),
            assistant(vec![call("s1", "ToolSearch", "{}")]),
            user(vec![result("s1", &found(&["mcp__a__b"]), true)]),
        ];
        let sent = body(&Turn {
            messages,
            tools: vec![spec("ToolSearch"), spec("mcp__a__b")],
            ..turn()
        });
        assert_eq!(sent.list("tools").len(), 2);
        assert!(!sent.at("input").to_json().contains("additional_tools"));
    }
}
