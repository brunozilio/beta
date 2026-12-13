use super::{parse, write};

#[test]
fn the_fields_and_the_instructions_are_read_from_the_file() {
    let text = "---\nname: spec\ndescription: \"Write the spec: \\\"carefully\\\"\"\ntools: [Read, grep]\nread_only: true\n---\n\n# Steps\n\n1. Read.\n";
    let document = parse(text).unwrap();
    assert_eq!(document.text("name"), Some("spec"));
    assert_eq!(
        document.text("description"),
        Some("Write the spec: \"carefully\"")
    );
    assert_eq!(
        document.list("tools"),
        Some(vec!["Read".to_string(), "grep".to_string()])
    );
    assert!(document.flag("read_only"));
    assert!(!document.flag("missing"));
    assert_eq!(document.body, "# Steps\n\n1. Read.");
}

#[test]
fn lists_folded_text_and_nested_maps_are_read_as_yaml_writes_them() {
    let text = "---\r\nname: 'it''s'\r\ndescription: >\r\n  one\r\n  two\r\ntools:\r\n  - Read\r\n  - \"grep\"\r\nmetadata:\r\n  name: other\r\n# a note\r\n---\r\nbody";
    let document = parse(text).unwrap();
    assert_eq!(document.text("name"), Some("it's"));
    assert_eq!(document.text("description"), Some("one two"));
    assert_eq!(
        document.list("tools"),
        Some(vec!["Read".to_string(), "grep".to_string()])
    );
    assert_eq!(document.text("metadata"), None);
    assert_eq!(document.body, "body");
}

#[test]
fn a_file_without_its_fences_or_with_a_bad_line_says_what_shape_it_needs() {
    assert!(parse("name: spec\n").unwrap_err().contains("`---`"));
    assert!(parse("---\nname: spec\n").unwrap_err().contains("closing"));
    assert!(
        parse("---\njust words\n---\n")
            .unwrap_err()
            .contains("`just words`")
    );
}

#[test]
fn what_is_written_reads_back_the_same() {
    let fields = [
        ("name", "spec".to_string()),
        ("description", "Say \"why\": then stop".to_string()),
    ];
    let text = write(&fields, "\n1. Read.\n");
    let document = parse(&text).unwrap();
    assert_eq!(document.text("name"), Some("spec"));
    assert_eq!(document.text("description"), Some("Say \"why\": then stop"));
    assert_eq!(document.body, "1. Read.");
}
