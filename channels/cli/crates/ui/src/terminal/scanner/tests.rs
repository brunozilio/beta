use super::{CELLS, TRAIL, position, scanner, strengths};
use crate::theme::{Level, Theme, strip};
use std::time::Duration;

#[test]
fn the_head_sweeps_right_then_back_left() {
    let sweep: Vec<usize> = (0..16).map(position).collect();
    assert_eq!(sweep, vec![0, 1, 2, 3, 4, 5, 6, 7, 6, 5, 4, 3, 2, 1, 0, 1]);
}

#[test]
fn a_trail_fades_behind_the_head() {
    let cells = strengths(5);
    assert_eq!(
        cells,
        [None, None, Some(0), Some(1), Some(2), Some(3), None, None]
    );
}

#[test]
fn the_trail_folds_onto_the_head_where_it_turns() {
    let cells = strengths(8);
    assert_eq!(cells[6], Some(TRAIL));
    assert_eq!(cells[7], Some(TRAIL - 1));
    assert_eq!(cells[5], Some(TRAIL - 3));
}

#[test]
fn the_scanner_starts_with_only_its_head_lit() {
    let theme = Theme::new(Level::Plain);
    let drawn = strip(&scanner(&theme, Duration::ZERO, true));
    assert_eq!(drawn, format!("■{}", "·".repeat(CELLS - 1)));
}

#[test]
fn without_motion_the_scanner_holds_still() {
    let theme = Theme::new(Level::Plain);
    let early = scanner(&theme, Duration::ZERO, false);
    let late = scanner(&theme, Duration::from_secs(9), false);
    assert_eq!(early, late);
    assert_eq!(strip(&early).chars().filter(|c| *c == '■').count(), 4);
}
