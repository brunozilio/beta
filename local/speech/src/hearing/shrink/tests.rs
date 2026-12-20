use super::Shrink;
use std::f32::consts::PI;

fn tone(hertz: f32, rate: f32, count: usize) -> Vec<f32> {
    (0..count)
        .map(|at| (2.0 * PI * hertz * at as f32 / rate).sin())
        .collect()
}

#[test]
fn three_samples_become_two() {
    let mut shrink = Shrink::default();
    let out: usize = tone(440.0, 24_000.0, 24_000)
        .chunks(480)
        .map(|piece| shrink.push(piece).len())
        .sum();
    assert!((15_970..=16_000).contains(&out), "{out}");
}

#[test]
fn a_voice_tone_keeps_its_shape_across_pieces() {
    let mut shrink = Shrink::default();
    let all: Vec<f32> = tone(1_000.0, 24_000.0, 24_000)
        .chunks(333)
        .flat_map(|piece| shrink.push(piece))
        .collect();
    let wanted = tone(1_000.0, 16_000.0, all.len());
    let worst = all[100..all.len() - 100]
        .iter()
        .zip(&wanted[100..])
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(worst < 0.02, "{worst}");
}

#[test]
fn a_tone_above_the_new_limit_fades_away() {
    let mut shrink = Shrink::default();
    let all = shrink.push(&tone(10_000.0, 24_000.0, 24_000));
    let loudest = all[100..]
        .iter()
        .fold(0.0f32, |most, value| most.max(value.abs()));
    assert!(loudest < 0.05, "{loudest}");
}
