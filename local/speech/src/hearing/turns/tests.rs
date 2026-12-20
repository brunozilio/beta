use super::{Heard, Turns};

fn quiet(seconds: f32) -> Vec<f32> {
    let count = (16_000.0 * seconds) as usize;
    (0..count)
        .map(|at| 0.0005 * ((at * 7919) % 13) as f32 / 13.0)
        .collect()
}

fn voice(seconds: f32, loudness: f32) -> Vec<f32> {
    let count = (16_000.0 * seconds) as usize;
    (0..count)
        .map(|at| loudness * (2.0 * std::f32::consts::PI * 220.0 * at as f32 / 16_000.0).sin())
        .collect()
}

fn heard(turns: &mut Turns, pieces: &[Vec<f32>]) -> Vec<Heard> {
    pieces.iter().flat_map(|piece| turns.feed(piece)).collect()
}

#[test]
fn silence_alone_is_never_a_turn() {
    let mut turns = Turns::default();
    assert!(heard(&mut turns, &[quiet(3.0)]).is_empty());
}

#[test]
fn speech_then_a_pause_ends_a_turn_with_the_sound_before_it() {
    let mut turns = Turns::default();
    let found = heard(&mut turns, &[quiet(1.0), voice(1.0, 0.2), quiet(1.5)]);
    assert_eq!(found.first(), Some(&Heard::Started));
    let Some(Heard::Ended(sound)) = found.get(1) else {
        panic!("the turn did not end: {found:?}");
    };
    assert!(sound.len() > 16_000);
    assert!(!turns.talking());
}

#[test]
fn a_short_knock_is_dropped() {
    let mut turns = Turns::default();
    let found = heard(&mut turns, &[quiet(1.0), voice(0.1, 0.3), quiet(1.5)]);
    assert_eq!(found, vec![Heard::Started, Heard::Dropped]);
}

#[test]
fn while_speaking_a_soft_echo_does_not_start_a_turn() {
    let mut turns = Turns::default();
    turns.strict(true);
    let found = heard(&mut turns, &[quiet(1.0), voice(0.5, 0.015)]);
    assert!(found.is_empty(), "{found:?}");
    turns.strict(false);
    let found = heard(&mut turns, &[voice(1.0, 0.015)]);
    assert_eq!(found.first(), Some(&Heard::Started));
}
