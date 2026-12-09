use sdk::ports;
use std::fs::File;
use std::io::Read;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub struct Random;

fn bytes(count: usize) -> Option<Vec<u8>> {
    let mut buffer = vec![0u8; count];
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut buffer))
        .ok()?;
    Some(buffer)
}

fn token_of(random: &[u8]) -> String {
    random
        .iter()
        .map(|byte| char::from(ALPHABET[usize::from(byte & 63)]))
        .collect()
}

fn uuid_of(mut random: [u8; 16]) -> String {
    random[6] = (random[6] & 0x0f) | 0x40;
    random[8] = (random[8] & 0x3f) | 0x80;
    let hex: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

impl ports::Random for Random {
    fn token(&self, length: usize) -> String {
        bytes(length)
            .map(|random| token_of(&random))
            .unwrap_or_default()
    }

    fn uuid(&self) -> String {
        bytes(16)
            .and_then(|random| <[u8; 16]>::try_from(random).ok())
            .map(uuid_of)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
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
}
