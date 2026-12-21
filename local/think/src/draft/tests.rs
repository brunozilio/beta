use super::choose::{Vocabulary, edge, vocabulary};
use super::pack::{group, widen};
use crate::top::ranking;

#[test]
fn a_group_keeps_zero_on_a_code_and_rounds_like_the_reference() {
    let values: Vec<f32> = (0..64).map(|i| (i as f32 - 20.0) / 64.0).collect();
    let (meta, codes) = group(&values);
    let scale = widen(&meta[..2])[0];
    let offset = widen(&meta[2..])[0];
    let decoded: Vec<f32> = (0..64)
        .map(|i| f32::from((codes[i / 2] >> (4 * (i % 2))) & 15).mul_add(scale, offset))
        .collect();
    let worst = values
        .iter()
        .zip(&decoded)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(
        worst <= scale.abs() * 0.51 + 1e-6,
        "worst {worst} scale {scale}"
    );
    assert!(decoded.iter().any(|value| value.abs() < 0.01));
}

#[test]
fn the_top_list_orders_by_value_then_by_lower_token() {
    let mut row = vec![0.0; 40];
    row[5] = 3.0;
    row[9] = 3.0;
    row[2] = 7.0;
    let best = ranking(&row);
    assert_eq!(best.len(), 32);
    assert_eq!(best[0], (7.0, 2));
    assert_eq!(best[1], (3.0, 5));
    assert_eq!(best[2], (3.0, 9));
    assert_eq!(best[3], (0.0, 0));
}

#[test]
fn the_vocabulary_widens_when_recent_text_leaves_it() {
    assert_eq!(vocabulary(&[10, 20, 248_045], 30), Vocabulary::Narrow);
    assert_eq!(vocabulary(&[10, 120_000], 30), Vocabulary::Subset);
    assert_eq!(vocabulary(&[200_000], 30), Vocabulary::Whole);
    let far: Vec<u32> = std::iter::once(200_000)
        .chain(std::iter::repeat_n(5, 70))
        .collect();
    assert_eq!(vocabulary(&far, 30), Vocabulary::Narrow);
}

#[test]
fn an_edge_multiplies_the_three_codes() {
    let ones = vec![1.0; 256];
    let twos = vec![2.0; 256];
    assert_eq!(edge(&ones, &twos, &ones), 512.0);
}
