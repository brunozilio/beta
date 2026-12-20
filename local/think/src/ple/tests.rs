use super::*;

const MULTIPLIERS: [u64; 3] = [23_703_573_157_769, 20_109_073_645_365, 8_052_911_324_071];

#[test]
fn the_first_token_hashes_as_if_an_end_came_before_it() {
    let sizes = vec![10_000_019; HEADS];
    let offsets = vec![0; HEADS];
    let alone = rows(&[42], 0, MULTIPLIERS, (&offsets, &sizes));
    let after_end = rows(&[END, END, 42], 2, MULTIPLIERS, (&offsets, &sizes));
    assert_eq!(alone, after_end);
}

#[test]
fn an_end_cuts_the_context_before_it() {
    let sizes = vec![10_000_019; HEADS];
    let offsets = vec![0; HEADS];
    let cut = rows(&[7, END, 42], 2, MULTIPLIERS, (&offsets, &sizes));
    let fresh = rows(&[9, END, 42], 2, MULTIPLIERS, (&offsets, &sizes));
    assert_eq!(cut, fresh);
}
