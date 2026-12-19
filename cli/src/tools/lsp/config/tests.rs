use super::*;

fn loaded(text: &str) -> Result<Vec<Entry>, String> {
    load(&json::parse(text).unwrap())
}

#[test]
fn each_language_names_its_server_its_file_endings_and_its_wait() {
    let entries = loaded(
            r#"{"lsp":{"java":{"command":"jdtls","args":["-data","/tmp/it's"],"extensions":[".java"]},
                       "python":{"command":"pyright-langserver","args":["--stdio"],"extensions":[".py",".PYI"],"timeout_ms":5000}}}"#,
        )
        .unwrap();
    assert_eq!(entries[0].command, r"'jdtls' '-data' '/tmp/it'\''s'");
    assert_eq!(entries[0].timeout_ms, 60_000);
    assert_eq!(entries[1].language, "python");
    assert_eq!(entries[1].timeout_ms, 5000);
    assert!(entries[1].serves("src/stubs/A.pyi"));
    assert!(!entries[0].serves("src/A.javax"));
}

#[test]
fn no_file_or_no_lsp_section_means_no_server() {
    assert_eq!(load(&Value::Null), Ok(Vec::new()));
    assert_eq!(loaded(r#"{"theme":"dark"}"#), Ok(Vec::new()));
}

#[test]
fn a_bad_entry_says_which_field_to_fix() {
    let error = loaded(r#"{"lsp":{"java":{"extensions":[".java"]}}}"#).unwrap_err();
    assert!(error.contains("lsp.java.command is missing"), "{error}");
    let error = loaded(r#"{"lsp":{"java":{"command":"jdtls","extensions":["java"]}}}"#);
    assert!(error.unwrap_err().contains("such as [\".java\"]"));
    let error = loaded(r#"{"lsp":{"Java":{"command":"jdtls","extensions":[".java"]}}}"#);
    assert!(error.unwrap_err().contains("lower-case"));
    let error = loaded(r#"{"lsp":{"java":{"command":"jdtls","args":[1],"extensions":[".java"]}}}"#);
    assert!(error.unwrap_err().contains("lsp.java.args"));
    assert!(loaded(r#"{"lsp":[]}"#).is_err());
}
