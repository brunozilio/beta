use super::common::{call_input, cut, finished, put, say, seal, think};
use super::{Step, fail};
use crate::jv::{Jv, Jx, parse};
use crate::{arr, obj};
use json::Value;
use sdk::{
    Block, Event, Frame, Image, Kind, Message, Model, Refusal, Role, StopReason, Turn, Usage,
};

fn result(id: &str, content: &str, is_error: bool) -> Value {
    let status = if is_error { "error" } else { "success" };
    obj! { "toolUseId" => id, "content" => arr![obj! { "text" => content }], "status" => status }
}

fn image_value(image: &Image) -> Value {
    let format = image
        .media_type
        .strip_prefix("image/")
        .unwrap_or(&image.media_type);
    let format = if format == "jpg" { "jpeg" } else { format };
    obj! { "format" => format, "source" => obj! { "bytes" => &image.data } }
}

fn user(model: &str, content: &str, images: Vec<Value>, results: Vec<Value>) -> Value {
    let mut input = obj! { "content" => content, "modelId" => model };
    if !images.is_empty() {
        input.set("images", Value::Array(images));
    }
    if !results.is_empty() {
        input.set("userInputMessageContext", obj! { "toolResults" => results });
    }
    obj! { "userInputMessage" => input }
}

fn message(message: &Message, model: &str) -> Value {
    let mut texts: Vec<&str> = Vec::new();
    let (mut images, mut results, mut calls) = (Vec::new(), Vec::new(), Vec::new());
    for block in &message.blocks {
        match block {
            Block::Text(text) | Block::Reminder(text) => texts.push(text),
            Block::Image(image) => images.push(image_value(image)),
            Block::ToolResult {
                id,
                content,
                is_error,
                images: found,
            } => {
                results.push(result(id, content, *is_error));
                images.extend(found.iter().flatten().map(image_value));
            }
            Block::ToolUse { id, name, input } => {
                calls.push(obj! { "toolUseId" => id, "name" => name, "input" => input.clone() });
            }
            _ => {}
        }
    }
    let content = texts.join("\n\n");
    if message.role == Role::User {
        return user(model, &content, images, results);
    }
    let mut reply = obj! { "content" => content };
    if !calls.is_empty() {
        reply.set("toolUses", Value::Array(calls));
    }
    obj! { "assistantResponseMessage" => reply }
}

fn open_with_system(messages: &mut [Value], system: &str) {
    let first = messages
        .iter_mut()
        .find_map(|each| each.field_mut("userInputMessage"));
    let Some(first) = first else { return };
    let text = first.text("content").to_string();
    let joined = if text.is_empty() {
        system.to_string()
    } else {
        format!("{system}\n\n{text}")
    };
    first.set("content", joined.jx());
}

fn with_tools(current: &mut Value, turn: &Turn) {
    let Some(input) = current.field_mut("userInputMessage") else {
        return;
    };
    if input.field_mut("userInputMessageContext").is_none() {
        input.set("userInputMessageContext", Value::Object(Vec::new()));
    }
    let tools = turn.tools.iter().map(|tool| {
        let schema = obj! { "json" => tool.schema.clone() };
        obj! { "toolSpecification" => obj! { "name" => &tool.name, "description" => &tool.description, "inputSchema" => schema } }
    });
    if let Some(context) = input.field_mut("userInputMessageContext") {
        context.set("tools", Value::Array(tools.collect()));
    }
}

pub fn body(turn: &Turn) -> Value {
    let mut messages: Vec<Value> = turn
        .messages
        .iter()
        .map(|each| message(each, &turn.model))
        .collect();
    if turn
        .messages
        .last()
        .is_none_or(|last| last.role != Role::User)
    {
        messages.push(user(&turn.model, "Continue.", Vec::new(), Vec::new()));
    }
    open_with_system(&mut messages, &turn.system);
    let mut current = messages.pop().unwrap_or(Value::Object(Vec::new()));
    if !turn.tools.is_empty() {
        with_tools(&mut current, turn);
    }
    let mut state = obj! { "chatTriggerType" => "MANUAL", "conversationId" => &turn.conversation, "currentMessage" => current };
    if !messages.is_empty() {
        state.set("history", Value::Array(messages));
    }
    obj! { "conversationState" => state, "output_config" => obj! { "effort" => &turn.effort } }
}

pub fn error(kind: &str, given: &Value) -> Refusal {
    let message = [given.text("message"), given.text("Message")]
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or(kind);
    let named = kind.rsplit('#').next().unwrap_or(kind);
    if given.text("reason") == "CONTENT_LENGTH_EXCEEDS_THRESHOLD" || message.contains("too long") {
        return Refusal::new(Kind::TooLong, message);
    }
    let found = match named {
        "AccessDeniedException" | "UnauthorizedException" | "ExpiredTokenException" => {
            Kind::Unauthorized
        }
        "ThrottlingException" | "ServiceUnavailableException" | "InternalServerException" => {
            Kind::Overloaded
        }
        _ => Kind::Provider,
    };
    Refusal::new(found, message)
}

struct Tool {
    id: String,
    name: String,
    json: String,
}

#[derive(Default)]
pub struct Fold {
    pub over: bool,
    text_open: bool,
    thinking_open: bool,
    signature: Option<String>,
    tool: Option<Tool>,
    called: bool,
    chars: u64,
    events: u64,
    stop: Option<StopReason>,
    context: Option<f64>,
    window: Option<u64>,
}

impl Fold {
    pub fn new(model: Option<&Model>) -> Self {
        Fold {
            window: model.and_then(|found| found.window),
            ..Fold::default()
        }
    }
}

fn close_text(fold: &mut Fold, out: &mut Vec<Event>) {
    if fold.text_open {
        cut(out);
    }
    fold.text_open = false;
}

fn close_thinking(fold: &mut Fold, out: &mut Vec<Event>) {
    if fold.thinking_open {
        seal(out, fold.signature.take(), None);
        cut(out);
    }
    fold.thinking_open = false;
    fold.signature = None;
}

fn close_tool(fold: &mut Fold, out: &mut Vec<Event>) -> Step {
    let Some(tool) = fold.tool.take() else {
        return Ok(());
    };
    fold.called = true;
    let input = call_input(&tool.name, &tool.json)?;
    put(
        out,
        Block::ToolUse {
            id: tool.id,
            name: tool.name,
            input,
        },
    );
    Ok(())
}

fn text(fold: &mut Fold, piece: &str, out: &mut Vec<Event>) {
    if piece.is_empty() {
        return;
    }
    close_thinking(fold, out);
    fold.chars += piece.chars().count() as u64;
    fold.text_open = true;
    say(out, piece);
}

fn reasoning(fold: &mut Fold, given: &Value, out: &mut Vec<Event>) {
    let piece = given.text("text");
    if !piece.is_empty() {
        close_text(fold, out);
        fold.thinking_open = true;
        think(out, piece);
    }
    if !given.text("signature").is_empty() {
        fold.signature = Some(given.text("signature").to_string());
    }
}

fn tool(fold: &mut Fold, given: &Value, out: &mut Vec<Event>) -> Step {
    let id = given.text("toolUseId");
    if fold.tool.as_ref().is_some_and(|open| open.id != id) {
        close_tool(fold, out)?;
    }
    if fold.tool.is_none() {
        close_text(fold, out);
        close_thinking(fold, out);
        fold.tool = Some(Tool {
            id: id.to_string(),
            name: given.text("name").to_string(),
            json: String::new(),
        });
    }
    let piece = given.text("input");
    fold.chars += piece.chars().count() as u64;
    if let Some(open) = fold.tool.as_mut() {
        open.json.push_str(piece);
    }
    if given.at("stop") == &Value::Bool(true) {
        close_tool(fold, out)?;
    }
    Ok(())
}

fn stop_reason(reason: &str) -> StopReason {
    match reason {
        "TOOL_USE" => StopReason::ToolUse,
        "MAX_TOKENS" | "CONTEXT_WINDOW_OVERFLOW" => StopReason::MaxTokens,
        "CONTENT_FILTERED" | "GUARDRAIL_INTERVENED" => StopReason::Refusal,
        _ => StopReason::EndTurn,
    }
}

fn event(fold: &mut Fold, kind: &str, payload: &Value, out: &mut Vec<Event>) -> Step {
    if kind != "initial-response" {
        fold.events += 1;
    }
    if !payload.text("modelId").is_empty() {
        out.push(Event::Served(payload.text("modelId").to_string()));
    }
    match kind {
        "assistantResponseEvent" => text(fold, payload.text("content"), out),
        "reasoningContentEvent" => reasoning(fold, payload, out),
        "toolUseEvent" => tool(fold, payload, out)?,
        "metadataEvent" => {
            if let Some(reason) = payload.at("stopReason").as_str() {
                fold.stop = Some(stop_reason(reason));
            }
        }
        "contextUsageEvent" => {
            if let Some(percent) = payload.number("contextUsagePercentage") {
                fold.context = Some(percent);
            }
        }
        "invalidStateEvent" => return fail(Kind::Provider, payload.text("message")),
        _ => {}
    }
    Ok(())
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, value)| value.as_str())
}

pub fn step(fold: &mut Fold, frame: &Frame, out: &mut Vec<Event>) -> Step {
    let Frame::Binary { headers, payload } = frame else {
        return Ok(());
    };
    let payload = parse(payload)
        .filter(Value::is_object)
        .unwrap_or(Value::Object(Vec::new()));
    match header(headers, ":message-type") {
        Some("exception" | "error") => {
            let kind = header(headers, ":exception-type")
                .or_else(|| header(headers, ":error-code"))
                .unwrap_or("");
            let found = error(kind, &payload);
            fail(found.kind, found.message)
        }
        Some("event") => event(
            fold,
            header(headers, ":event-type").unwrap_or(""),
            &payload,
            out,
        ),
        _ => Ok(()),
    }
}

pub fn end(fold: &mut Fold, out: &mut Vec<Event>) -> Step {
    if fold.events == 0 {
        return fail(Kind::Network, "the answer stopped before it was complete");
    }
    close_thinking(fold, out);
    close_text(fold, out);
    close_tool(fold, out)?;
    let stop = fold.stop.unwrap_or(if fold.called {
        StopReason::ToolUse
    } else {
        StopReason::EndTurn
    });
    let input = match (fold.context, fold.window) {
        (Some(percent), Some(window)) => {
            (percent.clamp(0.0, 100.0) / 100.0 * window as f64).round() as u64
        }
        _ => 0,
    };
    out.push(Event::Usage(Usage {
        input: Some(input),
        output: Some(fold.chars.div_ceil(4)),
        cache_read: Some(0),
        cache_write: Some(0),
        ..Usage::default()
    }));
    out.push(Event::Stop(stop));
    finished(&mut fold.over, out);
    Ok(())
}

pub fn classify(status: u16, text: &str) -> Refusal {
    let parsed = parse(text).unwrap_or(Value::Object(Vec::new()));
    let found = error(parsed.text("__type"), &parsed);
    if found.kind != Kind::Provider {
        return found;
    }
    match status {
        401 | 403 => Refusal::new(Kind::Unauthorized, text),
        429 | 500..=u16::MAX => Refusal::new(Kind::Overloaded, found.message),
        _ => Refusal::new(Kind::Provider, format!("HTTP {status}: {}", found.message)),
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{
        Delta, Folded, assistant, binary_fixture, binary_frame, binary_frames, call, read_tool,
        result, streamed, text, thought, turn, user,
    };
    use super::super::{Fold, Wire};
    use super::{body, classify};
    use crate::jv::Jv;
    use sdk::{Block, Frame, Image, Kind, Model, Refusal, State, StopReason, Turn};

    fn event(kind: &str, payload: &str) -> Vec<u8> {
        binary_frame(
            &[(":message-type", "event"), (":event-type", kind)],
            payload,
        )
    }

    fn decode(bytes: &[u8], window: Option<u64>) -> Folded {
        let frames = binary_frames(bytes).unwrap_or_default();
        let mut model = Model::new("kiro-subscription", "m", "m");
        model.window = window;
        let state = || State::new(Fold::new(Wire::EventStream, Some(&model), String::new()));
        let whole = streamed(state(), &frames, usize::MAX);
        assert_eq!(streamed(state(), &frames, 1), whole);
        whole
    }

    #[test]
    fn a_recorded_stream_is_read_frame_by_frame() {
        let frames = binary_frames(binary_fixture("text.bin")).unwrap_or_default();
        let kinds: Vec<&str> = frames
            .iter()
            .filter_map(|frame| match frame {
                Frame::Binary { headers, .. } => headers
                    .iter()
                    .find(|(name, _)| name == ":event-type")
                    .map(|(_, kind)| kind.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(frames.len(), 9);
        assert_eq!(kinds[0], "initial-response");
        assert_eq!(
            kinds
                .iter()
                .filter(|kind| **kind == "assistantResponseEvent")
                .count(),
            5
        );
        assert_eq!(kinds[kinds.len() - 1], "meteringEvent");
    }

    #[test]
    fn a_cut_or_oversized_message_is_an_error() {
        let bytes = binary_frame(&[(":event-type", "x")], "{}");
        assert!(binary_frames(&bytes[..bytes.len() - 3]).is_err());
        let mut huge = bytes.clone();
        huge[..4].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(binary_frames(&huge).is_err());
        assert_eq!(binary_frames(&[]), Ok(Vec::new()));
    }

    #[test]
    fn a_recorded_tool_call_becomes_one_tool_use() {
        let folded = decode(binary_fixture("tool_use.bin"), Some(200_000));
        assert!(folded.deltas.is_empty());
        assert_eq!(folded.stop, StopReason::ToolUse);
        assert_eq!(
            folded.blocks,
            vec![call(
                "tooluse_NIBnJChcQFKdtWOli9PNnD",
                "Read",
                r#"{"file_path":"/tmp/a.txt"}"#
            )]
        );
        assert!(folded.usage.input > 4000 && folded.usage.input < 5000);
        assert_eq!(decode(binary_fixture("tool_use.bin"), None).usage.input, 0);
    }

    #[test]
    fn recorded_text_streams_as_it_arrives() {
        let folded = decode(binary_fixture("text.bin"), None);
        assert_eq!(folded.blocks, vec![text("It contains: `pineapple 42`")]);
        assert_eq!(folded.deltas.len(), 5);
        assert_eq!(
            (folded.stop, folded.usage.input, folded.served.as_deref()),
            (StopReason::EndTurn, 0, Some("claude-haiku-4.5"))
        );
    }

    #[test]
    fn reasoning_comes_before_the_text_it_led_to() {
        let bytes = [
            event("reasoningContentEvent", r#"{"text":"hm"}"#),
            event("assistantResponseEvent", r#"{"content":"ok"}"#),
        ]
        .concat();
        let folded = decode(&bytes, None);
        assert_eq!(
            folded.deltas,
            vec![Delta::Thinking("hm".into()), Delta::Text("ok".into())]
        );
        assert_eq!(folded.blocks, vec![thought("hm", None, None), text("ok")]);
    }

    #[test]
    fn streamed_reasoning_is_thinking_with_its_signature_and_never_text() {
        let bytes = [
            event("reasoningContentEvent", r#"{"text":"Need the "}"#),
            event("reasoningContentEvent", r#"{"text":"file."}"#),
            event("reasoningContentEvent", r#"{"signature":"sig-1"}"#),
            event(
                "toolUseEvent",
                r#"{"toolUseId":"t1","name":"Read","input":"{}","stop":true}"#,
            ),
            event("metadataEvent", r#"{"stopReason":"TOOL_USE"}"#),
        ]
        .concat();
        let folded = decode(&bytes, None);
        assert_eq!(
            folded.deltas,
            vec![
                Delta::Thinking("Need the ".into()),
                Delta::Thinking("file.".into())
            ]
        );
        assert_eq!(
            folded.blocks,
            vec![
                thought("Need the file.", Some("sig-1"), None),
                call("t1", "Read", "{}")
            ]
        );
        assert_eq!(folded.stop, StopReason::ToolUse);
    }

    #[test]
    fn an_exception_in_the_stream_is_classified_and_an_empty_stream_is_cut() {
        let thrown = binary_frame(
            &[
                (":message-type", "exception"),
                (":exception-type", "ThrottlingException"),
            ],
            r#"{"message":"slow down"}"#,
        );
        assert_eq!(
            decode(&thrown, None).error,
            Some(Refusal::new(Kind::Overloaded, "slow down"))
        );
        assert_eq!(
            decode(&event("initial-response", "{}"), None)
                .error
                .map(|e| e.kind),
            Some(Kind::Network)
        );
    }

    #[test]
    fn refusals_are_classified() {
        let throttled = classify(
            429,
            r#"{"__type":"com.amazon.kiro#ThrottlingException","message":"slow"}"#,
        );
        assert_eq!(throttled, Refusal::new(Kind::Overloaded, "slow"));
        let invalid = r#"{"__type":"com.amazon.kiro.runtimeservice#ValidationException","message":"Invalid model ID.","reason":"INVALID_MODEL_ID"}"#;
        assert_eq!(
            classify(400, invalid),
            Refusal::new(Kind::Provider, "HTTP 400: Invalid model ID.")
        );
        let denied = r#"{"__type":"com.amazon.aws.codewhisperer#AccessDeniedException","message":"The bearer token included in the request is invalid."}"#;
        assert_eq!(classify(403, denied).kind, Kind::Unauthorized);
        let long = r#"{"__type":"x#ValidationException","message":"Input is too long.","reason":"CONTENT_LENGTH_EXCEEDS_THRESHOLD"}"#;
        assert_eq!(classify(400, long).kind, Kind::TooLong);
    }

    fn asked(messages: Vec<sdk::Message>) -> Turn {
        Turn {
            model: "claude-haiku-4.5".to_string(),
            system: "Be terse.".to_string(),
            messages,
            tools: vec![read_tool()],
            ..turn()
        }
    }

    #[test]
    fn a_first_turn_opens_with_the_system_prompt_and_offers_the_tools() {
        let sent = body(&asked(vec![user(vec![text("What is in a.txt?")])]));
        let state = sent.at("conversationState");
        let current = state.at("currentMessage").at("userInputMessage");
        assert_eq!(current.text("content"), "Be terse.\n\nWhat is in a.txt?");
        assert_eq!(
            (current.text("modelId"), state.text("chatTriggerType")),
            ("claude-haiku-4.5", "MANUAL")
        );
        assert!(state.get("history").is_none());
        let tool = &current.at("userInputMessageContext").list("tools")[0];
        assert_eq!(
            tool.at("toolSpecification")
                .at("inputSchema")
                .at("json")
                .text("type"),
            "object"
        );
    }

    #[test]
    fn tool_calls_go_to_the_history_and_their_results_to_the_current_message() {
        let sent = body(&asked(vec![
            user(vec![text("Read a")]),
            assistant(vec![
                thought("plan", None, None),
                text("Reading."),
                call("t1", "Read", r#"{"file_path":"a"}"#),
            ]),
            user(vec![result("t1", "pineapple", true)]),
        ]));
        let state = sent.at("conversationState");
        let history = state.list("history");
        assert_eq!(
            history[0].at("userInputMessage").text("content"),
            "Be terse.\n\nRead a"
        );
        assert_eq!(
            history[1].at("assistantResponseMessage").to_json(),
            r#"{"content":"Reading.","toolUses":[{"toolUseId":"t1","name":"Read","input":{"file_path":"a"}}]}"#
        );
        let current = state.at("currentMessage").at("userInputMessage");
        assert_eq!(current.text("content"), "");
        assert_eq!(
            current
                .at("userInputMessageContext")
                .at("toolResults")
                .to_json(),
            r#"[{"toolUseId":"t1","content":[{"text":"pineapple"}],"status":"error"}]"#
        );
        assert!(
            current
                .at("userInputMessageContext")
                .at("tools")
                .as_array()
                .is_some()
        );
    }

    #[test]
    fn the_conversation_id_the_effort_and_images_travel_with_the_turn() {
        let image = Block::Image(Image {
            media_type: "image/png".to_string(),
            data: "aGk=".to_string(),
        });
        let turn = Turn {
            effort: "xhigh".to_string(),
            ..asked(vec![user(vec![image, text("Color?")])])
        };
        let sent = body(&turn);
        assert_eq!(
            sent.at("conversationState").text("conversationId"),
            "00000000-0000-4000-8000-000000000001"
        );
        assert_eq!(sent.at("output_config").to_json(), r#"{"effort":"xhigh"}"#);
        let images = sent
            .at("conversationState")
            .at("currentMessage")
            .at("userInputMessage")
            .at("images")
            .to_json();
        assert_eq!(images, r#"[{"format":"png","source":{"bytes":"aGk="}}]"#);
    }
}
