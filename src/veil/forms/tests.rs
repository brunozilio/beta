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

#[test]
fn a_value_inside_a_longer_encoded_text_is_known_at_every_alignment() {
    let value = "ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH>?";
    let found = forms(value);
    let least = value.len() * 4 / 3 - 2;
    for before in ["", "u", "us", "user:", "KEY=\nTOKEN="] {
        for after in ["", "\n", "@h", "&x=1"] {
            let text = format!("{before}{value}{after}");
            for encoded in [
                encoding::base64::encode(text.as_bytes()),
                encoding::base64::encode_url(text.as_bytes()),
            ] {
                let known = |form: &String| form.len() >= least && encoded.contains(form.as_str());
                assert!(found.iter().any(known), "{before:?} {after:?} {encoded}");
            }
        }
    }
}

#[test]
fn hex_in_capitals_is_known_too() {
    assert!(forms("p@ss w\"rd/+x").contains(&"7040737320772272642F2B78".to_string()));
}
