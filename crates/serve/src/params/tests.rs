use super::{RUN_LIMIT, run_id, start};
use json::{Value, parse};

fn id(text: &str) -> Result<String, String> {
    run_id(&Value::String(text.to_string()), "run")
}

#[test]
fn a_run_id_holds_plain_characters_and_child_paths() {
    assert_eq!(id("order-1"), Ok("order-1".to_string()));
    assert_eq!(id("order-1/charge.2"), Ok("order-1/charge.2".to_string()));
    assert!(id(&"r".repeat(RUN_LIMIT)).is_ok());
}

#[test]
fn a_run_id_that_could_escape_a_folder_or_hide_a_character_is_refused() {
    for hostile in [
        "", "../x", "a//b", "/a", "a/", "a\nb", "a b", "é", "a\u{7f}",
    ] {
        assert!(id(hostile).is_err(), "{hostile:?}");
    }
    assert!(id(&"r".repeat(RUN_LIMIT + 1)).is_err());
}

#[test]
fn a_start_without_input_starts_with_null() {
    let read = start(&parse(r#"{"workflow":"order"}"#).unwrap()).unwrap();
    assert_eq!(read.input, Value::Null);
    assert_eq!(read.run, None);
    assert_eq!(read.version, None);
}
