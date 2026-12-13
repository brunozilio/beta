use super::plain_answer;

#[test]
fn plain_answers_skip_blank_lines_and_trim() {
    let mut input: &[u8] = b"\n  hi  \r\nrest";
    assert_eq!(
        plain_answer(&mut input).expect("first"),
        Some("hi".to_string())
    );
    assert_eq!(
        plain_answer(&mut input).expect("second"),
        Some("rest".to_string())
    );
    assert_eq!(plain_answer(&mut input).expect("end"), None);
}
