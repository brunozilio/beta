use super::*;
use ports::Random as _;

#[test]
fn a_token_has_the_asked_length_and_only_url_safe_characters() {
    let token = Random.token(64);
    assert_eq!(token.len(), 64);
    assert!(token.bytes().all(|byte| ALPHABET.contains(&byte)));
    assert_ne!(token, Random.token(64));
    assert_eq!(Random.token(0), "");
}

#[test]
fn a_uuid_has_the_version_4_shape() {
    let uuid = Random.uuid();
    let parts: Vec<usize> = uuid.split('-').map(str::len).collect();
    assert_eq!(parts, vec![8, 4, 4, 4, 12]);
    assert_eq!(uuid.as_bytes()[14], b'4');
    assert!("89ab".contains(&uuid[19..20]));
    assert!(uuid.chars().all(|c| c == '-' || c.is_ascii_hexdigit()));
    assert_ne!(uuid, Random.uuid());
}
