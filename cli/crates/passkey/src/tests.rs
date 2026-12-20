use super::{Asserted, Expected, Registered, asserted, registered};
use encoding::base64::decode;

mod given;

const EXPECTED: Expected = Expected {
    challenge: &[7; 32],
    origin: "https://agents.acme.com",
    rp: "agents.acme.com",
};

fn bytes(text: &str) -> Vec<u8> {
    decode(text).unwrap()
}

fn made() -> Registered {
    let (client, attestation) = (bytes(given::CREATED_CLIENT), bytes(given::ATTESTATION));
    registered(&client, &attestation, &EXPECTED).unwrap()
}

fn signed(client: &[u8], data: &[u8], signature: &[u8]) -> Result<u32, String> {
    let given = Asserted {
        client,
        data,
        signature,
    };
    asserted(&given, &made().key, &EXPECTED)
}

#[test]
fn a_passkey_is_made_and_then_signs_its_owner_in() {
    let made = made();
    assert_eq!(made.id, bytes(given::ID));
    assert_eq!((made.key.len(), made.count), (65, 0));
    let (client, data) = (bytes(given::CLIENT), bytes(given::DATA));
    assert_eq!(signed(&client, &data, &bytes(given::SIGNATURE)), Ok(5));
    let (data, signature) = (bytes(given::LATER_DATA), bytes(given::LATER_SIGNATURE));
    assert_eq!(signed(&client, &data, &signature), Ok(6));
}

#[test]
fn one_changed_bit_anywhere_is_refused() {
    let (client, data) = (bytes(given::CLIENT), bytes(given::DATA));
    let signature = bytes(given::SIGNATURE);
    for (at, _) in client.iter().enumerate() {
        let mut changed = client.clone();
        changed[at] ^= 1;
        assert!(signed(&changed, &data, &signature).is_err(), "client {at}");
    }
    for (at, _) in data.iter().enumerate() {
        let mut changed = data.clone();
        changed[at] ^= 1;
        assert!(signed(&client, &changed, &signature).is_err(), "data {at}");
    }
    for length in 0..data.len() {
        assert!(signed(&client, &data[..length], &signature).is_err());
    }
    assert!(signed(&client, &data, &bytes(given::LATER_SIGNATURE)).is_err());
    assert!(signed(&client, &data, &[]).is_err());
}

#[test]
fn making_one_asks_for_the_right_address_question_and_a_whole_answer() {
    let (client, attestation) = (bytes(given::CREATED_CLIENT), bytes(given::ATTESTATION));
    let told = |expected: Expected| registered(&client, &attestation, &expected);
    assert!(
        told(Expected {
            challenge: &[8; 32],
            ..EXPECTED
        })
        .is_err()
    );
    assert!(
        told(Expected {
            origin: "https://acme.com",
            ..EXPECTED
        })
        .is_err()
    );
    assert!(
        told(Expected {
            rp: "acme.com",
            ..EXPECTED
        })
        .is_err()
    );
    for length in 0..attestation.len() {
        assert!(registered(&client, &attestation[..length], &EXPECTED).is_err());
    }
    let longer = [&attestation[..], &[0]].concat();
    assert!(registered(&client, &longer, &EXPECTED).is_err());
    let used = bytes(given::CLIENT);
    assert!(registered(&used, &attestation, &EXPECTED).is_err());
}
