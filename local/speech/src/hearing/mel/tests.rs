use super::{BANDS, features};

#[test]
fn every_hundredth_of_a_second_makes_one_frame() {
    let found = features(&vec![0.0; 16_000]);
    assert_eq!(found.frames, 101);
    assert_eq!(found.values.len(), 101 * BANDS);
    assert!(found.values.iter().all(|value| value.is_finite()));
}

#[test]
fn a_high_tone_lights_higher_bands_than_a_low_one() {
    let tone = |hertz: f32| -> Vec<f32> {
        (0..16_000)
            .map(|at| (2.0 * std::f32::consts::PI * hertz * at as f32 / 16_000.0).sin())
            .collect()
    };
    let loudest = |samples: Vec<f32>| {
        let found = features(&samples);
        let middle = &found.values[50 * BANDS..51 * BANDS];
        let mut best = 0;
        for (at, value) in middle.iter().enumerate() {
            if *value > middle[best] {
                best = at;
            }
        }
        best
    };
    assert!(loudest(tone(300.0)) + 20 < loudest(tone(3_000.0)));
}
