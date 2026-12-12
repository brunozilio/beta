use super::text;
use json::parse;

#[test]
fn text_reads_a_string_argument_and_names_the_missing_one() {
    let args = parse(r#"{"path":"a.rs","limit":3}"#).unwrap();
    assert_eq!(text(&args, "path"), Ok("a.rs"));
    assert_eq!(
        text(&args, "limit"),
        Err("limit is missing; pass it as a string".to_string())
    );
}
