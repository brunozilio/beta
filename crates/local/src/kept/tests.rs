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

#[test]
fn a_kept_output_is_readable_by_its_owner_alone_and_its_name_cannot_be_guessed() {
    use std::os::unix::fs::PermissionsExt;
    let path = keep("secret output\n").unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let name = path.rsplit('/').next().unwrap();
    let token = name
        .trim_end_matches(".log")
        .rsplit("-output-")
        .next()
        .unwrap();
    assert_eq!(token.len(), 16);
    std::fs::remove_file(path).unwrap();
}
