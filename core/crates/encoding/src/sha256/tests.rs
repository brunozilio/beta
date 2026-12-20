use super::{Sha256, sha256_hex};

#[test]
fn matches_known_digests() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn matches_a_two_block_message() {
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

#[test]
fn feeding_a_message_in_pieces_gives_the_same_digest() {
    let message: Vec<u8> = (0..1000u32).map(|at| (at * 31 % 251) as u8).collect();
    for size in [1, 7, 63, 64, 65, 333] {
        let mut hasher = Sha256::default();
        message.chunks(size).for_each(|piece| hasher.update(piece));
        assert_eq!(hasher.hex(), sha256_hex(&message), "{size}");
    }
}
