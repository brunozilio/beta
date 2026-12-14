use super::{Veil, key};
use json::Value;
use testkit::Shelf;

const TOKEN: &str = "ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH";

fn veil() -> Veil {
    Veil::new("k", &Value::Null)
}

#[test]
fn a_credential_and_personal_data_become_codes_and_come_back() {
    let veil = veil();
    let text = format!("use {TOKEN} and mail maria.silva@acme.com.br, CPF 529.982.247-25");
    let hidden = veil.hide(&text);
    assert!(
        !hidden.contains(TOKEN) && !hidden.contains("maria.silva") && !hidden.contains("529.982")
    );
    assert!(
        hidden.contains("⟦secret:") && hidden.contains("⟦pii:"),
        "{hidden}"
    );
    assert_eq!(veil.reveal(&hidden), text);
}

#[test]
fn the_same_value_gets_the_same_code_in_every_text_and_every_session() {
    let first = veil().hide(&format!("a {TOKEN}"));
    let again = veil().hide(&format!("b {TOKEN}"));
    assert_eq!(first[2..], again[2..]);
    let other = Veil::new("another key", &Value::Null).hide(&format!("a {TOKEN}"));
    assert_ne!(first, other);
}

#[test]
fn a_known_value_is_hidden_even_where_the_scan_would_miss_it() {
    let veil = veil();
    veil.hide(&format!("token {TOKEN}"));
    let hidden = veil.hide(&format!("x{TOKEN}y"));
    assert!(!hidden.contains(TOKEN), "{hidden}");
}

#[test]
fn test_values_and_plain_text_are_left_alone() {
    let text = "docker run -e POSTGRES_PASSWORD=123 postgres; mail dev@example.com";
    assert_eq!(veil().hide(text), text);
}

#[test]
fn turned_off_it_hides_nothing_and_says_nothing_but_still_reveals() {
    let veil = veil();
    let hidden = veil.hide(TOKEN);
    veil.configure(&json::parse(r#"{"hide_sensitive":false}"#).unwrap());
    assert_eq!(veil.hide(TOKEN), TOKEN);
    assert_eq!(veil.note(), None);
    assert_eq!(veil.reveal(&hidden), TOKEN);
}

#[test]
fn the_key_is_made_once_and_kept_in_the_vault() {
    let shelf = Shelf::default();
    let bench = testkit::Bench::default();
    let made = key(&shelf, &bench).unwrap();
    assert_eq!(key(&shelf, &bench).unwrap(), made);
}

#[test]
fn a_text_seen_before_is_answered_again_without_a_new_scan() {
    let veil = veil();
    let text = format!("use {TOKEN}");
    let first = veil.hide(&text);
    assert_eq!(veil.hide(&text), first);
    assert_eq!(veil.remembered(), 1);
}

#[test]
fn the_encodings_of_a_known_value_are_hidden_too_and_come_back_as_they_were() {
    let veil = veil();
    veil.hide(&format!("token {TOKEN}"));
    let based = encoding::base64::encode(TOKEN.as_bytes());
    let hexed: String = TOKEN.bytes().map(|byte| format!("{byte:02x}")).collect();
    let mail = "maria.silva@acme.com.br";
    veil.hide(mail);
    let text = format!("b64 {based} hex {hexed} url maria.silva%40acme.com.br");
    let hidden = veil.hide(&text);
    assert!(
        !hidden.contains(&based) && !hidden.contains(&hexed),
        "{hidden}"
    );
    assert!(!hidden.contains("maria.silva"), "{hidden}");
    assert_eq!(hidden.matches("⟦secret:").count(), 2, "{hidden}");
    assert_eq!(veil.reveal(&hidden), text);
    assert_eq!(veil.reveal(&veil.hide(TOKEN)), TOKEN);
}

#[test]
fn a_code_carries_sixty_four_bits_of_the_digest() {
    let hidden = veil().hide(TOKEN);
    let hex = hidden.trim_start_matches("⟦secret:").trim_end_matches('⟧');
    assert_eq!(hex.len(), 16, "{hidden}");
    assert!(hex.bytes().all(|byte| byte.is_ascii_hexdigit()));
}

#[test]
fn the_note_no_longer_teaches_a_way_around_the_codes() {
    assert!(!super::text::NOTE.contains("base64`"));
    assert!(!super::text::NOTE.contains("printf"));
    assert!(super::text::NOTE.contains("cannot be sent to the network"));
}
