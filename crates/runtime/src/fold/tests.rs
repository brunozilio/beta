use super::Fold;
use crate::shape::{Piece, Shape, Stream};
use sdk::{Block, Event, Kind, Refusal, StopReason, Usage};
use testkit::Screen;

fn text(piece: &str) -> Event {
    Event::Text(piece.to_string())
}

#[test]
fn pieces_join_into_one_block_until_a_break() {
    let screen = Screen::default();
    let mut fold = Fold::shaped(None);
    fold.take(
        vec![text("Hel"), text("lo"), Event::Break, text("Bye")],
        &screen,
    );
    assert_eq!(
        fold.reply.blocks,
        vec![
            Block::Text("Hello".to_string()),
            Block::Text("Bye".to_string())
        ]
    );
    assert_eq!(screen.said(), "HelloBye");
}

#[test]
fn a_seal_signs_the_thinking_block_before_it() {
    let screen = Screen::default();
    let mut fold = Fold::shaped(None);
    let seal = Event::Seal {
        payload: Some("sig".to_string()),
        origin: None,
    };
    fold.take(vec![Event::Thinking("hm".to_string()), seal], &screen);
    assert_eq!(
        fold.reply.blocks,
        vec![Block::Thinking {
            text: "hm".to_string(),
            payload: Some("sig".to_string()),
            origin: None,
        }]
    );
}

#[test]
fn usage_adds_cached_tokens_to_the_input_and_keeps_the_last_report() {
    let screen = Screen::default();
    let mut fold = Fold::shaped(None);
    let first = Usage {
        input: Some(10),
        cache_read: Some(90),
        ..Usage::default()
    };
    let last = Usage {
        output: Some(7),
        ..Usage::default()
    };
    fold.take(vec![Event::Usage(first), Event::Usage(last)], &screen);
    assert_eq!((fold.reply.input, fold.reply.output), (100, 7));
    let kept = &fold.reply.usage;
    assert_eq!((kept.cache_read, kept.cache_write), (Some(90), Some(0)));
    assert_eq!(kept.credits, None);
}

#[test]
fn the_usage_of_a_call_keeps_every_field_last_reported_with_its_credits() {
    let screen = Screen::default();
    let mut fold = Fold::shaped(None);
    let metered = Usage {
        input: Some(40),
        output: Some(5),
        credits: Some(0.25),
        ..Usage::default()
    };
    fold.take(vec![Event::Usage(metered.clone())], &screen);
    assert_eq!(fold.reply.usage, metered);
    assert_eq!(fold.reply.input, 40);
}

#[test]
fn nothing_is_taken_after_the_end_or_an_error() {
    let screen = Screen::default();
    let mut fold = Fold::shaped(None);
    let stop = Event::Stop(StopReason::ToolUse);
    fold.take(vec![stop, Event::Done, text("late")], &screen);
    assert!(fold.done && fold.reply.blocks.is_empty());
    assert_eq!(fold.reply.stop, StopReason::ToolUse);

    let mut failed = Fold::shaped(None);
    let error = Event::Error(Refusal::new(Kind::Overloaded, "busy"));
    failed.take(vec![error, text("late")], &screen);
    assert!(failed.settled() && failed.reply.blocks.is_empty());
}

#[derive(Default)]
struct Holding {
    held: std::sync::Mutex<String>,
    seen: std::sync::Mutex<Vec<(Stream, String, bool)>>,
}

impl Shape for Holding {
    fn request(&self, _turn: &mut sdk::Turn) -> Result<(), String> {
        Ok(())
    }

    fn piece(&self, kind: Stream, text: &str, last: bool) -> Option<Piece> {
        crate::held(&self.seen).push((kind, text.to_string(), last));
        if kind == Stream::ToolInput {
            return Some(Piece::Both(text.replace("[code]", "secret")));
        }
        if kind == Stream::Thinking {
            return Some(Piece::Shown(text.replace("[code]", "secret")));
        }
        let mut held = crate::held(&self.held);
        held.push_str(text);
        if !last && held.contains('[') && !held.contains(']') {
            return Some(Piece::Both(String::new()));
        }
        Some(Piece::Both(
            std::mem::take(&mut *held).replace("[code]", "secret"),
        ))
    }
}

#[test]
fn a_shape_holds_an_unfinished_piece_back_and_releases_it_when_the_block_closes() {
    let screen = Screen::default();
    let holding = Holding::default();
    let mut fold = Fold::shaped(Some(&holding));
    fold.take(
        vec![
            text("key: [co"),
            text("de] and [co"),
            Event::Break,
            text("ok"),
        ],
        &screen,
    );
    fold.settle(&screen);
    assert_eq!(
        fold.reply.blocks,
        vec![
            Block::Text("key: secret and [co".to_string()),
            Block::Text("ok".to_string())
        ]
    );
    assert_eq!(screen.said(), "key: secret and [cook");
    let closing = crate::held(&holding.seen)
        .iter()
        .filter(|seen| seen.2)
        .count();
    assert_eq!(closing, 2);
}

#[test]
fn a_shape_changes_a_tool_calls_arguments_through_their_json() {
    let screen = Screen::default();
    let holding = Holding::default();
    let mut fold = Fold::shaped(Some(&holding));
    let call = |input: &str| {
        Event::Block(Block::ToolUse {
            id: "1".to_string(),
            name: "look".to_string(),
            input: json::parse(input).unwrap(),
        })
    };
    fold.take(
        vec![call(r#"{"key":"[code]"}"#), call(r#"{"[code]":1}"#)],
        &screen,
    );
    let inputs: Vec<String> = fold
        .reply
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::ToolUse { input, .. } => Some(input.to_json()),
            _ => None,
        })
        .collect();
    assert_eq!(inputs, vec![r#"{"key":"secret"}"#, r#"{"secret":1}"#]);
}

#[test]
fn a_piece_shaped_only_for_the_screen_keeps_the_model_s_own_text() {
    let screen = Screen::default();
    let holding = Holding::default();
    let mut fold = Fold::shaped(Some(&holding));
    fold.take(
        vec![Event::Thinking("use [code] here".to_string())],
        &screen,
    );
    fold.settle(&screen);
    assert_eq!(
        fold.reply.blocks,
        vec![Block::Thinking {
            text: "use [code] here".to_string(),
            payload: None,
            origin: None,
        }]
    );
    assert_eq!(screen.thought(), "use secret here");
}

#[test]
fn a_usage_report_with_one_cache_count_keeps_the_other_already_reported() {
    let screen = Screen::default();
    let mut fold = Fold::shaped(None);
    let written = Usage {
        input: Some(10),
        cache_write: Some(50),
        ..Usage::default()
    };
    let read = Usage {
        cache_read: Some(90),
        ..Usage::default()
    };
    fold.take(vec![Event::Usage(written), Event::Usage(read)], &screen);
    let kept = &fold.reply.usage;
    assert_eq!((kept.cache_read, kept.cache_write), (Some(90), Some(50)));
    assert_eq!(fold.reply.input, 150);
}

#[test]
fn counts_too_large_to_add_stay_at_the_largest_input() {
    let screen = Screen::default();
    let mut fold = Fold::shaped(None);
    let huge = Usage {
        input: Some(u64::MAX),
        cache_read: Some(u64::MAX),
        cache_write: Some(7),
        ..Usage::default()
    };
    fold.take(vec![Event::Usage(huge)], &screen);
    assert_eq!(fold.reply.input, u64::MAX);
}
