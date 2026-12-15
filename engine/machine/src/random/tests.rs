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

#[test]
fn a_fraction_is_drawn_from_zero_up_to_but_never_reaching_one() {
    assert_eq!(fraction_of([0; 8]), 0.0);
    assert!(fraction_of([0xff; 8]) < 1.0);
    assert!(fraction_of([0x80, 0, 0, 0, 0, 0, 0, 0]) == 0.5);
    let drawn: Vec<f64> = (0..32).map(|_| Random.fraction()).collect();
    assert!(drawn.iter().all(|fraction| (0.0..1.0).contains(fraction)));
    assert!(drawn.windows(2).any(|pair| pair[0] != pair[1]));
}
