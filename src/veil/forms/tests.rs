use super::forms;

#[test]
fn a_value_brings_its_common_encodings_and_never_itself() {
    let found = forms("p@ss w\"rd/+x");
    for wanted in [
        "cEBzcyB3InJkLyt4",
        "cEBzcyB3InJkLyt4Cg==",
        "cEBzcyB3InJkLyt4Cg",
        "p%40ss%20w%22rd%2F%2Bx",
        "p%40ss%20w%22rd%2f%2bx",
        "7040737320772272642f2b78",
        "p@ss w\\\"rd/+x",
    ] {
        assert!(
            found.iter().any(|form| form == wanted),
            "{wanted}: {found:?}"
        );
    }
    assert!(!found.iter().any(|form| form == "p@ss w\"rd/+x"));
}

#[test]
fn url_safe_and_padded_base64_are_both_known() {
    let found = forms("\u{fb}\u{ff}\u{fe}>>?");
    let standard = encoding::base64::encode("\u{fb}\u{ff}\u{fe}>>?".as_bytes());
    let url = encoding::base64::encode_url("\u{fb}\u{ff}\u{fe}>>?".as_bytes());
    assert_ne!(standard.trim_end_matches('='), url);
    assert!(
        found.contains(&standard) && found.contains(&url),
        "{found:?}"
    );
    let plain = forms("abcdefghij");
    assert!(plain.contains(&"YWJjZGVmZ2hpag==".to_string()));
    assert!(plain.contains(&"YWJjZGVmZ2hpag".to_string()));
    assert_eq!(
        plain
            .iter()
            .filter(|form| *form == "YWJjZGVmZ2hpag")
            .count(),
        1
    );
}
