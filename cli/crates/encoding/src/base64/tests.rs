use super::{decode, encode, encode_url};

#[test]
fn pads_short_tails() {
    assert_eq!(encode(b""), "");
    assert_eq!(encode(b"f"), "Zg==");
    assert_eq!(encode(b"fo"), "Zm8=");
    assert_eq!(encode(b"foo"), "Zm9v");
    assert_eq!(encode(b"foobar"), "Zm9vYmFy");
    assert_eq!(encode("é".as_bytes()), "w6k=");
}

#[test]
fn url_form_has_no_padding_or_plus() {
    assert_eq!(encode_url(&[0xfb, 0xff]), "-_8");
    assert_eq!(encode_url(b"f"), "Zg");
}

#[test]
fn decodes_both_alphabets_with_or_without_padding() {
    assert_eq!(decode("Zm9vYmFy").unwrap(), b"foobar");
    assert_eq!(decode("Zg==").unwrap(), b"f");
    assert_eq!(decode("-_8").unwrap(), [0xfb, 0xff]);
    assert_eq!(decode("+/8=").unwrap(), [0xfb, 0xff]);
    assert!(decode("a b").is_err());
}
