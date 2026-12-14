use super::partition;

#[test]
fn groups_are_a_partition_only_when_each_call_shows_once() {
    assert!(partition(&[vec![2, 0], vec![1]], 3));
    assert!(!partition(&[vec![0, 1]], 3));
    assert!(!partition(&[vec![0, 1], vec![1, 2]], 3));
    assert!(!partition(&[vec![0, 1, 2, 3]], 3));
}
