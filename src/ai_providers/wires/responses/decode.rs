use super::output::output_item;
use super::refusal::fail_with;
use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::common::{finished, say, sse_data, think};
use crate::ai_providers::wires::{Step, fail};
use json::Value;
use sdk::{Event, Frame, Kind, StopReason, Usage};

#[derive(Default)]
pub struct Fold {
    pub over: bool,
    pub(super) finals: Vec<String>,
    pub(super) said: bool,
    pub(super) text_since: bool,
    pub(super) thought: bool,
    pub(super) thought_since: bool,
    pub(super) any: bool,
    pub(super) called: bool,
    pub(super) searches: u64,
    pub(super) seen: Vec<String>,
    pub(super) calling: Option<String>,
    pub(super) stop: Option<StopReason>,
}

fn final_text(fold: &mut Fold, text: &str) {
    if !text.is_empty() && !fold.finals.iter().any(|known| known == text) {
        fold.finals.push(text.to_string());
    }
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

#[cfg(test)]
mod tests {
    use crate::ai_providers::wires::Wire;
    use crate::ai_providers::wires::responses::ORIGIN;
    use crate::ai_providers::wires::testing::{
        Delta, both, call, datas, fixture, run, sse_frames, text, thought,
    };
    use sdk::{Block, Kind, StopReason};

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
}
