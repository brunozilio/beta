use std::io::{Read, Write};

use encoding::base64;
use encoding::sha1::sha1;

const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const LARGEST: u64 = 256 * 1024 * 1024;
const TEXT: u8 = 0x1;
const BINARY: u8 = 0x2;
const CONTINUATION: u8 = 0x0;
const CLOSE: u8 = 0x8;

pub fn accept_key(key: &str) -> String {
    base64::encode(&sha1(format!("{}{GUID}", key.trim()).as_bytes()))
}

pub fn read_text(reader: &mut impl Read) -> Result<Option<String>, String> {
    let mut message = Vec::new();
    let mut texting = false;
    loop {
        let (last, opcode, payload) = read_frame(reader)?;
        match opcode {
            CLOSE => return Ok(None),
            TEXT => {
                texting = true;
                message = payload;
            }
            CONTINUATION if texting => message.extend_from_slice(&payload),
            _ => continue,
        }
        if message.len() as u64 > LARGEST {
            return Err("a WebSocket message is over 256 MiB".to_string());
        }
        if last && texting {
            return String::from_utf8(message)
                .map(Some)
                .map_err(|_| "a WebSocket message is not UTF-8".to_string());
        }
    }
}

fn read_frame(reader: &mut impl Read) -> Result<(bool, u8, Vec<u8>), String> {
    let mut head = [0u8; 2];
    fill(reader, &mut head)?;
    let last = head[0] & 0x80 != 0;
    let opcode = head[0] & 0x0f;
    let masked = head[1] & 0x80 != 0;
    let length = match head[1] & 0x7f {
        126 => {
            let mut bytes = [0u8; 2];
            fill(reader, &mut bytes)?;
            u64::from(u16::from_be_bytes(bytes))
        }
        127 => {
            let mut bytes = [0u8; 8];
            fill(reader, &mut bytes)?;
            u64::from_be_bytes(bytes)
        }
        short => u64::from(short),
    };
    if length > LARGEST {
        return Err("a WebSocket frame is over 256 MiB".to_string());
    }
    let mut mask = [0u8; 4];
    if masked {
        fill(reader, &mut mask)?;
    }
    let mut payload = vec![0u8; length as usize];
    fill(reader, &mut payload)?;
    if masked {
        for (at, byte) in payload.iter_mut().enumerate() {
            *byte ^= mask[at % 4];
        }
    }
    Ok((last, opcode, payload))
}

fn fill(reader: &mut impl Read, buffer: &mut [u8]) -> Result<(), String> {
    reader
        .read_exact(buffer)
        .map_err(|e| format!("the WebSocket closed: {e}"))
}

pub fn write_text(writer: &mut impl Write, text: &str) -> Result<(), String> {
    write_frame(writer, TEXT, text.as_bytes())
}

pub fn write_binary(writer: &mut impl Write, bytes: &[u8]) -> Result<(), String> {
    write_frame(writer, BINARY, bytes)
}

pub fn write_close(writer: &mut impl Write) -> Result<(), String> {
    write_frame(writer, CLOSE, &[])
}

fn write_frame(writer: &mut impl Write, opcode: u8, payload: &[u8]) -> Result<(), String> {
    let mut head = vec![0x80 | opcode];
    match payload.len() {
        short @ 0..126 => head.push(short as u8),
        medium @ 126..65536 => {
            head.push(126);
            head.extend_from_slice(&(medium as u16).to_be_bytes());
        }
        long => {
            head.push(127);
            head.extend_from_slice(&(long as u64).to_be_bytes());
        }
    }
    writer
        .write_all(&head)
        .and_then(|_| writer.write_all(payload))
        .and_then(|_| writer.flush())
        .map_err(|e| format!("the WebSocket closed: {e}"))
}

#[cfg(test)]
mod tests {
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
}
