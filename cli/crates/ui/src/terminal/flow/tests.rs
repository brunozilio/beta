use super::*;
use crate::keys::Key;
use std::sync::mpsc;

const LONG: &str = "the quick brown fox jumps over the lazy dog and keeps running through \
    the forest until the river bends towards the old mill by the road";

fn screen(columns: usize) -> Terminal<Vec<u8>> {
    let (_, receiver) = mpsc::channel();
    Terminal::mirror(Vec::new(), columns, 30, receiver)
}

fn resized(term: &mut Terminal<Vec<u8>>, columns: usize) {
    term.on_key(Key::Resize { columns, rows: 30 });
    term.refresh().expect("refresh");
}

fn laid(label: &'static str) -> Laid {
    Arc::new(move |columns| format!("{label} at {columns}: {LONG}"))
}

fn conversation(term: &mut Terminal<Vec<u8>>) {
    term.print(&format!("welcome\n{LONG}")).expect("print");
    term.echo(&format!("please {LONG}")).expect("echo");
    term.stream(&format!("first idea\n{LONG}\n"), true)
        .expect("think");
    term.stream(
        &format!("# Answer\n{LONG}\n\n```\nlet x = 1;\n```\n- {LONG}\n"),
        false,
    )
    .expect("say");
    term.print_call_laid("Read", laid("Read")).expect("call");
    term.print_call_laid("Bash", laid("Bash")).expect("call");
    term.attach_result("Read", "short", &format!("full {LONG}"))
        .expect("result");
    term.attach_folded("folded", &format!("unfolded {LONG}"))
        .expect("folded");
    term.stream(&format!("Then {LONG} and"), false)
        .expect("say");
}

fn fold_rows(term: &Terminal<Vec<u8>>) -> Vec<usize> {
    let folds = term.folds.iter();
    folds.map(|fold| term.row_of(fold.entry)).collect()
}

fn call_rows(term: &Terminal<Vec<u8>>) -> Vec<(String, usize)> {
    let calls = term.calls.iter();
    calls
        .map(|(name, entry)| (name.clone(), term.row_of(*entry)))
        .collect()
}

fn same(resized: &Terminal<Vec<u8>>, fresh: &Terminal<Vec<u8>>) {
    assert_eq!(resized.transcript, fresh.transcript);
    assert_eq!(resized.stream.partial, fresh.stream.partial);
    assert_eq!(resized.stream.first, fresh.stream.first);
    assert_eq!(resized.partial_line(), fresh.partial_line());
    assert_eq!(fold_rows(resized), fold_rows(fresh));
    assert_eq!(call_rows(resized), call_rows(fresh));
    assert_eq!(resized.frame(), fresh.frame());
}

#[test]
fn a_resize_lays_the_whole_transcript_out_again_at_the_new_width() {
    for (from, to) in [(44, 90), (90, 44), (60, 31)] {
        let mut term = screen(from);
        conversation(&mut term);
        resized(&mut term, to);
        let mut fresh = screen(to);
        conversation(&mut fresh);
        fresh.refresh().expect("refresh");
        same(&term, &fresh);
        let widest = term.transcript.iter().map(|row| theme::width(row)).max();
        assert!(widest.is_some_and(|widest| widest <= term.columns()));
    }
}

#[test]
fn text_wrapped_on_a_narrow_screen_fills_a_wider_one_after_a_resize() {
    let mut term = screen(30);
    term.stream(&format!("{LONG}\n"), false).expect("say");
    term.end_stream().expect("end");
    let narrow = term.transcript.len();
    resized(&mut term, 200);
    assert_eq!(term.transcript.len(), 2, "{:?}", term.transcript);
    assert!(narrow > 4 && theme::strip(&term.transcript[1]).ends_with("by the road"));
}

#[test]
fn what_follows_a_resize_lands_where_it_would_have_without_one() {
    let mut term = screen(44);
    conversation(&mut term);
    resized(&mut term, 90);
    let mut fresh = screen(90);
    conversation(&mut fresh);
    for each in [&mut term, &mut fresh] {
        each.stream(&format!(" more words\n```\n{LONG}\n"), false)
            .expect("say");
        each.attach_result_laid("Bash", laid("done"))
            .expect("result");
        each.on_key(Key::Expand);
        each.on_key(Key::Expand);
        each.on_key(Key::Expand);
        each.refresh().expect("refresh");
    }
    same(&term, &fresh);
    let rows: Vec<String> = term
        .transcript
        .iter()
        .map(|row| theme::strip(row))
        .collect();
    let at = |text: &str| rows.iter().position(|row| row.contains(text));
    assert_eq!(at("done at 88"), at("Bash at 88").map(|call| call + 2));
    assert!(at("unfolded the quick").is_some() && at("first idea").is_some());
    assert!(at("full the quick").is_some() && term.folds.is_empty());
}

#[test]
fn an_expanded_fold_stays_expanded_and_a_folded_one_stays_folded_over_a_resize() {
    let mut term = screen(50);
    term.attach_folded("first", &format!("opened {LONG}"))
        .expect("folded");
    term.attach_folded("second", &format!("hidden {LONG}"))
        .expect("folded");
    term.expand_fold(0);
    resized(&mut term, 34);
    let shown = theme::strip(&term.transcript.join("\n"));
    assert!(shown.contains("opened the quick") && !shown.contains("hidden"));
    assert!(shown.contains("second"));
    term.on_key(Key::Expand);
    let shown = theme::strip(&term.transcript.join("\n"));
    assert!(shown.contains("hidden the quick"), "{shown}");
}

#[test]
fn a_thought_still_open_at_a_resize_folds_into_one_line_when_it_ends() {
    let mut term = screen(40);
    term.print("before").expect("print");
    term.stream(&format!("{LONG}\nsecond thought"), true)
        .expect("think");
    resized(&mut term, 70);
    let hidden = term.hidden_thought(true);
    assert!(hidden.start == term.row_of(term.stream.at) + 2 && hidden.end <= term.transcript.len());
    term.stream(" goes on\n", true).expect("think");
    term.end_stream().expect("end");
    let rows: Vec<String> = term
        .transcript
        .iter()
        .map(|row| theme::strip(row))
        .collect();
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert!(rows[3].contains("Thought for 0s"));
    term.on_key(Key::Expand);
    let shown = theme::strip(&term.transcript.join("\n"));
    assert!(shown.contains("second thought goes on"), "{shown}");
}

#[test]
fn a_mark_taken_before_a_resize_still_retracts_exactly_what_followed_it() {
    let mut term = screen(40);
    term.print(LONG).expect("print");
    let mark = term.mark();
    term.attach(&format!("passing {LONG}")).expect("attach");
    resized(&mut term, 90);
    let mut fresh = screen(90);
    fresh.print(LONG).expect("print");
    term.retract(mark).expect("retract");
    assert_eq!(term.transcript, fresh.transcript);
}

#[test]
fn a_resize_keeps_the_place_the_person_scrolled_to() {
    let mut term = screen(40);
    for at in 0..40 {
        term.print(&format!("entry {at} {LONG}")).expect("print");
    }
    term.scroll = term.transcript.len() - term.row_of(21);
    resized(&mut term, 90);
    let bottom = term.transcript.len() - term.scroll;
    assert_eq!(bottom, term.row_of(21));
    term.scroll = 0;
    resized(&mut term, 50);
    assert_eq!(term.scroll, 0);
}

#[test]
fn text_streamed_in_pieces_wraps_like_the_same_text_laid_out_at_once() {
    let text = format!("# Title\n{LONG}\n```\ncode {LONG}\n```\n* {LONG}\n> {LONG}");
    let mut term = screen(37);
    let letters: Vec<char> = text.chars().collect();
    for piece in letters.chunks(7) {
        let piece: String = piece.iter().collect();
        term.stream(&piece, false).expect("say");
    }
    let flowed = flow(&term.theme, &text, false, term.columns());
    assert_eq!(term.transcript[1..], flowed.rows);
    assert_eq!(term.stream.partial, flowed.partial);
}
