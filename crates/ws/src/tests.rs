use super::*;

fn masked(opcode: u8, last: bool, payload: &[u8]) -> Vec<u8> {
    let mask = [1u8, 2, 3, 4];
    let mut frame = vec![if last { 0x80 } else { 0 } | opcode];
    match payload.len() {
        short @ 0..126 => frame.push(0x80 | short as u8),
        medium => {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(medium as u16).to_be_bytes());
        }
    }
    frame.extend_from_slice(&mask);
    frame.extend(payload.iter().enumerate().map(|(at, b)| b ^ mask[at % 4]));
    frame
}

#[test]
fn the_accept_key_matches_rfc_6455() {
    assert_eq!(
        accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
    );
}

#[test]
fn masked_and_fragmented_text_is_joined_and_other_frames_are_skipped() {
    let long = "x".repeat(300);
    let mut wire = masked(0x9, true, b"ping");
    wire.extend(masked(TEXT, false, b"hel"));
    wire.extend(masked(CONTINUATION, true, b"lo"));
    wire.extend(masked(TEXT, true, long.as_bytes()));
    wire.extend(masked(CLOSE, true, b""));
    let mut reader = wire.as_slice();
    assert_eq!(read_text(&mut reader), Ok(Some("hello".to_string())));
    assert_eq!(read_text(&mut reader), Ok(Some(long)));
    assert_eq!(read_text(&mut reader), Ok(None));
    assert!(read_text(&mut reader).is_err());
}

#[test]
fn binary_frames_carry_raw_bytes() {
    let mut wire = Vec::new();
    write_binary(&mut wire, &[0xff, 0x00, 0x1b]).unwrap();
    assert_eq!(wire, vec![0x82, 3, 0xff, 0x00, 0x1b]);
}

#[test]
fn written_frames_are_read_back() {
    for size in [5, 300, 70_000] {
        let text = "y".repeat(size);
        let mut wire = Vec::new();
        write_text(&mut wire, &text).unwrap();
        assert_eq!(read_text(&mut wire.as_slice()), Ok(Some(text)));
    }
}

const FROM_A_CLIENT: Reading = Reading {
    masked: true,
    largest: 1024,
};

#[test]
fn a_frame_a_client_did_not_mask_is_refused() {
    let mut wire = Vec::new();
    write_text(&mut wire, "hello").unwrap();
    let refused = read_message(&mut wire.as_slice(), FROM_A_CLIENT).unwrap_err();
    assert!(refused.contains("not masked"), "{refused}");
    let mut wire = Vec::new();
    write_masked(&mut wire, "hello", [9, 8, 7, 6]).unwrap();
    assert_eq!(
        read_message(&mut wire.as_slice(), FROM_A_CLIENT),
        Ok(Message::Text("hello".to_string()))
    );
}

#[test]
fn a_frame_or_a_message_over_the_limit_is_refused_before_it_is_read() {
    let declared = [0x81u8, 0x80 | 127, 0, 0, 0, 0, 0x10, 0, 0, 0];
    let refused = read_message(&mut declared.as_slice(), FROM_A_CLIENT).unwrap_err();
    assert!(refused.contains("is over 1 KiB"), "{refused}");
    let mut wire = masked(TEXT, false, &[b'a'; 600]);
    wire.extend(masked(CONTINUATION, true, &[b'b'; 600]));
    let refused = read_message(&mut wire.as_slice(), FROM_A_CLIENT).unwrap_err();
    assert!(refused.contains("is over"), "{refused}");
    let mut fits = masked(TEXT, false, &[b'a'; 600]);
    fits.extend(masked(CONTINUATION, true, &[b'b'; 424]));
    assert!(read_message(&mut fits.as_slice(), FROM_A_CLIENT).is_ok());
}

#[test]
fn a_ping_is_handed_over_to_be_answered_with_its_own_bytes() {
    let wire = masked(0x9, true, b"still there?");
    let ping = read_message(&mut wire.as_slice(), FROM_A_CLIENT);
    assert_eq!(ping, Ok(Message::Ping(b"still there?".to_vec())));
    let mut pong = Vec::new();
    write_pong(&mut pong, b"still there?").unwrap();
    assert_eq!(pong[..2], [0x8a, 12]);
    assert_eq!(&pong[2..], b"still there?");
    let long = masked(0x9, true, &[0u8; 200]);
    assert!(read_message(&mut long.as_slice(), FROM_A_CLIENT).is_err());
}
