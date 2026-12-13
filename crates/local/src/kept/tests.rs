use super::keep;

#[test]
fn a_kept_output_is_a_new_file_holding_the_whole_text() {
    let first = keep("one\ntwo\n").unwrap();
    let second = keep("three\n").unwrap();
    assert_ne!(first, second);
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "one\ntwo\n");
    assert_eq!(std::fs::read_to_string(&second).unwrap(), "three\n");
    std::fs::remove_file(first).unwrap();
    std::fs::remove_file(second).unwrap();
}
