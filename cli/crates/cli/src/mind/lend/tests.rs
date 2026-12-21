use super::lines;

#[test]
fn only_whole_lines_cross_until_the_end_takes_the_rest() {
    let mut kept = "data: a\ndata: b".as_bytes().to_vec();
    assert_eq!(lines(&mut kept, false), "data: a\n");
    assert_eq!(lines(&mut kept, false), "");
    kept.extend_from_slice("ç\n".as_bytes());
    assert_eq!(lines(&mut kept, false), "data: bç\n");
    kept.extend_from_slice(b"tail");
    assert_eq!(lines(&mut kept, true), "tail");
    assert!(kept.is_empty());
}
