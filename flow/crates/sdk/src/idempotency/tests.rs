use super::*;

#[test]
fn hashes_with_fnv1a_128() {
    assert_eq!(fnv1a(b""), OFFSET);
    assert_eq!(
        format!("{:032x}", fnv1a(b"a")),
        "d228cb696f1a8caf78912b704e4a8964"
    );
    assert_eq!(
        format!("{:032x}", fnv1a(b"foobar")),
        "343e1662793c64bf6f0d3597ba446f18"
    );
}

#[test]
fn the_key_is_the_same_on_every_replay() {
    let first = key("run-1", "charge", 1, 2);
    assert_eq!(first, key("run-1", "charge", 1, 2));
    assert_eq!(first.len(), 32);
    assert!(
        first
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
}

#[test]
fn the_key_changes_with_each_part() {
    let base = key("run-1", "charge", 1, 1);
    assert_ne!(base, key("run-2", "charge", 1, 1));
    assert_ne!(base, key("run-1", "refund", 1, 1));
    assert_ne!(base, key("run-1", "charge", 2, 1));
    assert_ne!(base, key("run-1", "charge", 1, 2));
}

#[test]
fn the_key_cannot_be_forged_by_moving_text_between_run_and_node() {
    assert_ne!(key("ab", "c", 1, 1), key("a", "bc", 1, 1));
    assert_ne!(key("", "abc", 1, 1), key("abc", "", 1, 1));
}
