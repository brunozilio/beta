use super::parse;

fn json_of(text: &str) -> String {
    parse(text).unwrap().to_json()
}

#[test]
fn settings_tables_and_comments_are_read() {
    let text = "# top\nmodel = \"mock:demo\" # which model\nlimit = 1_000\nfast = true\n\n[providers.grok]\napi = 'https://x.ai/v1'\n";
    assert_eq!(
        json_of(text),
        r#"{"model":"mock:demo","limit":1000,"fast":true,"providers":{"grok":{"api":"https://x.ai/v1"}}}"#
    );
}

#[test]
fn a_list_of_tables_keeps_each_entry_apart() {
    let text = "[[hooks]]\non = \"stop\"\ncommand = \"make check\"\n\n[[hooks]]\non = \"before_tool\"\ntool = \"bash\"\nagent = \"explore\"\n";
    assert_eq!(
        json_of(text),
        r#"{"hooks":[{"on":"stop","command":"make check"},{"on":"before_tool","tool":"bash","agent":"explore"}]}"#
    );
}

#[test]
fn lists_inline_tables_dotted_names_and_escapes_are_read() {
    let text = "names = [\n  \"a\",\n  \"b\", # last\n]\npoint = { x = 1, y = -2.5 }\na.b = \"say \\\"hi\\\"\\n\"\n\"odd key\" = 'c:\\path'\n";
    assert_eq!(
        json_of(text),
        r#"{"names":["a","b"],"point":{"x":1,"y":-2.5},"a":{"b":"say \"hi\"\n"},"odd key":"c:\\path"}"#
    );
}

#[test]
fn mistakes_name_the_line_and_the_fix() {
    let unquoted = parse("a = 1\nmodel = mock\n").unwrap_err();
    assert!(
        unquoted.starts_with("line 2:") && unquoted.contains("between quotes"),
        "{unquoted}"
    );
    assert!(parse("a = 1\na = 2\n").unwrap_err().contains("set twice"));
    assert!(parse("a = \"open\n").unwrap_err().contains("closing quote"));
    assert!(parse("a = 1 b = 2\n").unwrap_err().contains("own line"));
    assert!(parse("[table\n").is_err());
    assert!(parse("= 3\n").unwrap_err().contains("name is missing"));
    assert!(parse("a = 1\n[a]\nb = 2\n").is_err());
}

#[test]
fn an_empty_file_is_an_empty_table() {
    assert_eq!(json_of("\n# nothing\n"), "{}");
}

#[test]
fn a_value_nested_too_deep_is_refused_instead_of_overflowing_the_stack() {
    let deep = format!("x = {}", "[".repeat(100_000));
    assert!(parse(&deep).unwrap_err().contains("flatten the value"));
    let tables = format!("x = {}", "{a = ".repeat(100_000));
    assert!(parse(&tables).unwrap_err().contains("flatten the value"));
    let fine = format!("x = {}1{}\n", "[".repeat(60), "]".repeat(60));
    assert!(parse(&fine).is_ok());
}
