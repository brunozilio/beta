use super::{deeper, forms};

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

fn hexed(text: &str) -> String {
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

fn percented(text: &str) -> String {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
    let escaped = |byte: u8| match plain(byte) {
        true => char::from(byte).to_string(),
        false => format!("%{byte:02X}"),
    };
    text.bytes().map(escaped).collect()
}

#[test]
fn an_encoding_of_an_encoding_is_known_at_every_alignment() {
    let value = "ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH>?";
    let found = deeper(value);
    let around = format!("user:{value}\n");
    let inner = [
        encoding::base64::encode(value.as_bytes()),
        encoding::base64::encode_url(value.as_bytes()),
        encoding::base64::encode(around.as_bytes()),
        hexed(value),
        hexed(value).to_uppercase(),
        percented(value),
    ];
    for once in inner {
        let mut outer = vec![hexed(&once), hexed(&once).to_uppercase(), percented(&once)];
        for before in ["", "t", "to", "key="] {
            let text = format!("{before}{once}&x=1");
            outer.push(encoding::base64::encode(text.as_bytes()));
            outer.push(encoding::base64::encode_url(text.as_bytes()));
        }
        for twice in outer.into_iter().filter(|twice| *twice != once) {
            let known = |form: &String| form.len() >= value.len() && twice.contains(form.as_str());
            assert!(found.iter().any(known), "{once} {twice}");
        }
    }
}

#[test]
fn the_second_level_never_repeats_the_first_and_stays_small() {
    let value = "p@ss w\"rd/+x>?\u{fb}\u{ff}~ and more of it";
    let first = forms(value);
    let second = deeper(value);
    assert!(second.iter().all(|form| !first.contains(form)));
    assert!(second.len() <= 110, "{}", second.len());
    let token = deeper("ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH");
    assert!(token.len() <= 30, "{}", token.len());
}
