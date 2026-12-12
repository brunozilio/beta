use super::Fold;
use sdk::{Block, Event, Kind, Refusal, StopReason, Usage};
use testkit::Screen;

fn text(piece: &str) -> Event {
    Event::Text(piece.to_string())
}

#[test]
fn pieces_join_into_one_block_until_a_break() {
    let screen = Screen::default();
    let mut fold = Fold::new();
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
    let mut fold = Fold::new();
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
    let mut fold = Fold::new();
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
    let mut fold = Fold::new();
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
    let mut fold = Fold::new();
    let stop = Event::Stop(StopReason::ToolUse);
    fold.take(vec![stop, Event::Done, text("late")], &screen);
    assert!(fold.done && fold.reply.blocks.is_empty());
    assert_eq!(fold.reply.stop, StopReason::ToolUse);

    let mut failed = Fold::new();
    let error = Event::Error(Refusal::new(Kind::Overloaded, "busy"));
    failed.take(vec![error, text("late")], &screen);
    assert!(failed.settled() && failed.reply.blocks.is_empty());
}
