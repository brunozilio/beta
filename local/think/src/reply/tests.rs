use super::*;
use crate::top::ranking;

#[test]
fn greedy_picks_the_highest_and_the_lowest_id_on_a_tie() {
    let greedy = Sampling {
        temperature: 0.0,
        top_k: 20,
        top_p: 1.0,
        seed: 1,
    };
    let mut state = 1;
    assert_eq!(
        pick(&ranking(&[0.1, 3.0, 3.0, -1.0]), &greedy, &mut state),
        1
    );
}

#[test]
fn sampling_keeps_to_the_top_choices() {
    let narrow = Sampling {
        temperature: 1.0,
        top_k: 2,
        top_p: 1.0,
        seed: 7,
    };
    let mut state = 7;
    for _ in 0..200 {
        let token = pick(&ranking(&[5.0, -9.0, 4.5, -9.0, 0.0]), &narrow, &mut state);
        assert!(token == 0 || token == 2);
    }
}

#[test]
fn a_small_top_p_leaves_only_the_likeliest() {
    let sharp = Sampling {
        temperature: 1.0,
        top_k: 20,
        top_p: 0.1,
        seed: 3,
    };
    let mut state = 3;
    for _ in 0..50 {
        assert_eq!(pick(&ranking(&[1.0, 8.0, 2.0]), &sharp, &mut state), 1);
    }
}

#[test]
fn ranking_keeps_the_highest_first_and_the_lowest_id_on_a_tie() {
    let logits: Vec<f32> = (0..100).map(|index| (index % 7) as f32).collect();
    let ranked = ranking(&logits);
    assert_eq!(ranked.len(), KEPT);
    assert_eq!(ranked.first(), Some(&(6.0, 6)));
    assert_eq!(ranked.get(1), Some(&(6.0, 13)));
}
