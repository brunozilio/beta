use super::*;

#[test]
fn clipboard_code_wraps_the_encoded_text() {
    assert_eq!(osc52("hi"), "\x1b]52;c;aGk=\x07");
}
