use std::io::{Read, Write};

use encoding::base64;
use encoding::sha1::sha1;

const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
pub const LARGEST: usize = 32 * 1024 * 1024;
const CONTROL: u64 = 125;
const TEXT: u8 = 0x1;
const BINARY: u8 = 0x2;
const CONTINUATION: u8 = 0x0;
const CLOSE: u8 = 0x8;
const PING: u8 = 0x9;
const PONG: u8 = 0xa;

pub fn accept_key(key: &str) -> String {
    base64::encode(&sha1(format!("{}{GUID}", key.trim()).as_bytes()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Text(String),
    Ping(Vec<u8>),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub masked: bool,
    pub largest: usize,
}

const FROM_A_SERVER: Reading = Reading {
    masked: false,
    largest: LARGEST,
};

pub fn read_text(reader: &mut impl Read) -> Result<Option<String>, String> {
    loop {
        match read_message(reader, FROM_A_SERVER)? {
            Message::Text(text) => return Ok(Some(text)),
            Message::Close => return Ok(None),
            Message::Ping(_) => {}
        }
    }
}

pub fn read_message(reader: &mut impl Read, reading: Reading) -> Result<Message, String> {
    let mut message = Vec::new();
    let mut texting = false;
    loop {
        let room = reading.largest.saturating_sub(message.len());
        let (last, opcode, payload) = read_frame(reader, reading.masked, room)?;
        match opcode {
            CLOSE => return Ok(Message::Close),
            PING => return Ok(Message::Ping(payload)),
            TEXT => {
                texting = true;
                message = payload;
            }
            CONTINUATION if texting => message.extend_from_slice(&payload),
            _ => continue,
        }
        if last && texting {
            return String::from_utf8(message)
                .map(Message::Text)
                .map_err(|_| "a WebSocket message is not UTF-8".to_string());
        }
    }
}

fn read_frame(
    reader: &mut impl Read,
    masking: bool,
    room: usize,
) -> Result<(bool, u8, Vec<u8>), String> {
    let mut head = [0u8; 2];
    fill(reader, &mut head)?;
    let last = head[0] & 0x80 != 0;
    let opcode = head[0] & 0x0f;
    let masked = head[1] & 0x80 != 0;
    if masking && !masked {
        return Err("a WebSocket frame from a client was not masked".to_string());
    }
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
    let control = opcode & 0x8 != 0;
    if control && (length > CONTROL || !last) {
        return Err("a WebSocket control frame is over 125 bytes or split".to_string());
    }
    if length > room as u64 {
        return Err(format!(
            "a WebSocket message is over {} KiB",
            room.max(1).div_ceil(1024)
        ));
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

pub fn write_pong(writer: &mut impl Write, payload: &[u8]) -> Result<(), String> {
    write_frame(writer, PONG, payload)
}

pub fn write_masked(writer: &mut impl Write, text: &str, mask: [u8; 4]) -> Result<(), String> {
    let payload = text.as_bytes();
    let mut frame = vec![0x80 | TEXT];
    match payload.len() {
        short @ 0..126 => frame.push(0x80 | short as u8),
        medium @ 126..65536 => {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(medium as u16).to_be_bytes());
        }
        long => {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(long as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(&mask);
    frame.extend(
        payload
            .iter()
            .enumerate()
            .map(|(at, byte)| byte ^ mask[at % 4]),
    );
    writer
        .write_all(&frame)
        .and_then(|_| writer.flush())
        .map_err(|e| format!("the WebSocket closed: {e}"))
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
mod tests;
