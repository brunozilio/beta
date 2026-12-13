use super::refusal::error;
use super::search::{billed, grounding, searched, server_tool};
use super::{ORIGIN, is_server_tool};
use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::common::{cut, finished, put, say, seal, sse_data, think};
use crate::ai_providers::wires::{Step, fail};
use json::Value;
use sdk::{Block, Event, Frame, Kind, Modal, StopReason, Usage};

const REFUSED: [&str; 6] = [
    "SAFETY",
    "RECITATION",
    "BLOCKLIST",
    "PROHIBITED_CONTENT",
    "SPII",
    "IMAGE_SAFETY",
];

#[derive(Default)]
pub struct Fold {
    pub over: bool,
    text_open: bool,
    thinking_open: bool,
    signature: Option<String>,
    calls: u64,
    pub(super) response: String,
    pub(super) model: String,
    pub(super) queries: Vec<String>,
    pub(super) sources: Vec<String>,
    pub(super) open: Vec<String>,
    pub(super) searches: u64,
    finish: Option<String>,
}

pub(super) fn close_text(fold: &mut Fold, out: &mut Vec<Event>) {
    if fold.text_open {
        cut(out);
    }
    fold.text_open = false;
}

pub(super) fn close_thinking(fold: &mut Fold, out: &mut Vec<Event>) {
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

pub(super) fn or_else<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.is_empty() { fallback } else { value }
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

#[cfg(test)]
mod tests;
