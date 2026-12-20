use super::{Echo, Spot, mark};
use crate::screen::{SYNC_OFF, SYNC_ON};

const SPOT: Spot = Spot {
    row: 9,
    column: 6,
    room: 10,
    left: 0,
};

fn ready(spot: Spot) -> Echo {
    let mut echo = Echo::default();
    assert_eq!(echo.shown(&mark(0, Some(spot))), "");
    echo
}

fn drawn(column: usize, text: &str, end: usize) -> String {
    format!("{SYNC_ON}\x1b[10;{column}H\x1b[0m{text}\x1b[10;{end}H\x1b[?25h{SYNC_OFF}")
}

#[test]
fn a_letter_is_drawn_at_once_over_whatever_was_hinted_there() {
    let mut echo = ready(SPOT);
    assert_eq!(echo.typed("a"), drawn(7, "a         ", 8));
    assert_eq!(echo.typed("é"), drawn(7, "aé        ", 9));
}

#[test]
fn a_frame_drops_what_the_session_took_and_keeps_the_rest_on_top() {
    let mut echo = ready(SPOT);
    echo.typed("a");
    echo.typed("b");
    let spot = Spot {
        column: 7,
        room: 9,
        left: 1,
        ..SPOT
    };
    let frame = format!("{SYNC_ON}row{SYNC_OFF}{}", mark(1, Some(spot)));
    let ahead = drawn(8, "b        ", 9);
    let ahead = ahead.strip_prefix(SYNC_ON).unwrap();
    assert_eq!(echo.shown(&frame), format!("{SYNC_ON}row{ahead}"));
    let frame = format!("{SYNC_ON}row{SYNC_OFF}{}", mark(2, Some(spot)));
    assert_eq!(echo.shown(&frame), format!("{SYNC_ON}row{SYNC_OFF}"));
}

#[test]
fn backspace_takes_back_what_was_typed_and_then_what_the_session_shows() {
    let mut echo = ready(Spot { left: 1, ..SPOT });
    echo.typed("a");
    assert_eq!(echo.typed("\x7f"), drawn(7, "          ", 7));
    assert_eq!(echo.typed("\x7f"), drawn(6, "           ", 6));
    assert_eq!(echo.typed("\x7f"), drawn(6, "           ", 6));
}

#[test]
fn nothing_is_guessed_after_a_key_that_may_do_anything() {
    let mut echo = ready(SPOT);
    assert_eq!(echo.typed("\r"), "");
    assert_eq!(echo.typed("a"), "");
    assert_eq!(echo.shown(&mark(1, Some(SPOT))), drawn(7, "a         ", 8));
}

#[test]
fn nothing_is_drawn_where_the_session_gave_no_place_such_as_a_hidden_field() {
    let mut echo = Echo::default();
    assert_eq!(echo.typed("a"), "");
    echo.shown(&mark(0, Some(SPOT)));
    assert_eq!(echo.shown(&mark(0, None)), "");
    assert_eq!(echo.typed("secret"), "");
}

#[test]
fn typing_stops_at_the_edge_of_the_box_and_the_shell_mark_waits_for_the_session() {
    let mut echo = ready(Spot { room: 3, ..SPOT });
    assert_eq!(echo.typed("ab"), drawn(7, "ab ", 9));
    assert_eq!(echo.typed("c"), drawn(7, "ab ", 9));
    let mut echo = ready(SPOT);
    assert_eq!(echo.typed("!"), "");
}

#[test]
fn output_without_a_mark_passes_untouched_and_a_mark_inside_it_is_not_taken() {
    let mut echo = Echo::default();
    assert_eq!(echo.shown("plain"), "plain");
    let odd = format!("{}text", mark(4, Some(SPOT)));
    assert_eq!(echo.shown(&odd), odd);
}
