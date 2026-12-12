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
