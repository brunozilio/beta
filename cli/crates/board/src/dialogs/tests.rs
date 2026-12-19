use super::said_back;
use crate::testing::parsed;

#[test]
fn what_was_chosen_is_told_by_its_label_and_a_secret_never_is() {
    let pick = parsed(r#"{"kind":"pick","choices":["a","b"]}"#);
    assert_eq!(said_back(&pick, Some(&parsed("1"))), "b");
    assert_eq!(said_back(&pick, Some(&parsed(r#"{"index":0}"#))), "a");
    assert_eq!(said_back(&pick, Some(&parsed("7"))), "Done");
    let secret = parsed(r#"{"kind":"secret"}"#);
    assert_eq!(said_back(&secret, Some(&parsed(r#""hush""#))), "Sent");
    let words = parsed(r#"{"kind":"text"}"#);
    assert_eq!(said_back(&words, Some(&parsed(r#""Ana""#))), "Ana");
}
