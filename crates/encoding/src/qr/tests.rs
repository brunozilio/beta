use super::*;

#[test]
fn alignment_centers_follow_the_standard_table() {
    assert_eq!(alignment_centers(2), vec![6, 18]);
    assert_eq!(alignment_centers(6), vec![6, 34]);
    assert_eq!(alignment_centers(7), vec![6, 22, 38]);
    assert_eq!(alignment_centers(8), vec![6, 24, 42]);
    assert_eq!(alignment_centers(9), vec![6, 26, 46]);
    assert_eq!(alignment_centers(10), vec![6, 28, 50]);
}

#[test]
fn a_short_text_makes_a_version_one_code_with_its_finders() {
    let code = encode(b"beta").unwrap();
    assert_eq!(code.size, 21);
    for (x, y) in [(0, 0), (6, 0), (0, 6), (20, 0), (0, 20), (2, 2)] {
        assert!(code.dark(x, y), "({x},{y}) should be dark");
    }
    assert!(!code.dark(1, 1));
    assert!(!code.dark(7, 7));
    assert!(code.dark(8, 13));
}

#[test]
fn a_long_link_grows_the_version_and_too_long_is_refused() {
    let link = "x".repeat(150);
    assert_eq!(encode(link.as_bytes()).unwrap().size, 17 + 4 * 7);
    assert!(encode(&[b'x'; 300]).is_err());
}
