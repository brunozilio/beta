use super::{NONE, chained, shape};

fn words(parents: &[Option<usize>]) -> Vec<u32> {
    shape(parents)
        .unwrap_or_default()
        .into_iter()
        .map(f32::to_bits)
        .collect()
}

#[test]
fn a_branch_sees_its_ancestors_and_counts_its_depth() {
    let found = words(&[None, Some(0), Some(0), Some(2)]);
    assert_eq!(&found[..4], &[NONE, 0, 1, 0]);
    assert_eq!(&found[8..12], &[0, 1, 0b101, 0]);
    assert_eq!(&found[12..], &[2, 2, 0b1101, 0]);
}

#[test]
fn a_row_before_its_parent_is_refused() {
    assert!(shape(&[None, Some(2), Some(0)]).is_err());
    assert!(shape(&[Some(0)]).is_err());
}

#[test]
fn a_plain_chain_is_known_as_one() {
    assert!(chained(&[None, Some(0), Some(1)]));
    assert!(!chained(&[None, Some(0), Some(0)]));
}
