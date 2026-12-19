use super::*;
use crate::theme::Level;

const LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

fn plain() -> Theme {
    Theme::new(Level::Plain)
}

fn marker(lines: &[String]) -> (usize, String) {
    let track = &lines[3];
    let at = track.chars().position(|letter| letter == '▲').unwrap();
    let label: String = lines[4]
        .chars()
        .skip(at)
        .take_while(|c| *c != ' ')
        .collect();
    (at, label)
}

#[test]
fn the_marker_sits_under_the_chosen_level() {
    let slider = Slider::new("Effort", &LEVELS, 1);
    let lines = slider.lines(&plain(), 80);
    assert_eq!(lines[0], "Effort");
    assert!(lines[2].starts_with("  Faster") && lines[2].ends_with("Smarter"));
    assert!(lines[4].contains("low") && lines[4].trim_end().ends_with("max"));
    let (_, label) = marker(&lines);
    assert!("medium".contains(&label) && !label.is_empty(), "{label}");
}

#[test]
fn arrows_move_within_the_ends_and_enter_confirms() {
    let mut slider = Slider::new("Effort", &LEVELS, 0);
    assert_eq!(slider.answer(&Key::Left), None);
    assert_eq!(slider.selected, 0);
    slider.answer(&Key::Right);
    slider.answer(&Key::Tab);
    assert_eq!(slider.selected, 2);
    slider.answer(&Key::End);
    slider.answer(&Key::Right);
    assert_eq!(slider.selected, 4);
    assert_eq!(slider.answer(&Key::Enter), Some(Some(4)));
    assert_eq!(slider.answer(&Key::Escape), Some(None));
}

#[test]
fn the_marker_moves_right_as_the_level_rises() {
    let at = |selected| marker(&Slider::new("Effort", &LEVELS, selected).lines(&plain(), 80)).0;
    assert!((0..4).all(|level| at(level) < at(level + 1)));
}

#[test]
fn a_narrow_screen_still_fits_every_level() {
    let lines = Slider::new("Effort", &LEVELS, 4).lines(&plain(), 30);
    assert!(
        LEVELS.iter().all(|level| lines[4].contains(level)),
        "{}",
        lines[4]
    );
}
