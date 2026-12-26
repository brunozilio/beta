use std::io::{self, Read, Write};

pub const OUTPUT: u8 = b'o';
pub const ENDED: u8 = b'x';
pub const LOST: u8 = b'l';
pub const REFUSED: u8 = b'r';
pub const INPUT: u8 = b'i';
pub const CLOSED: u8 = b'c';
const LONGEST: u32 = 16 * 1024 * 1024;

pub fn send(socket: &mut impl Write, kind: u8, bytes: &[u8]) -> io::Result<()> {
    let length = u32::try_from(bytes.len()).map_err(io::Error::other)?;
    let mut head = vec![kind];
    head.extend_from_slice(&length.to_be_bytes());
    socket.write_all(&head)?;
    socket.write_all(bytes)?;
    socket.flush()
}

pub fn read(socket: &mut impl Read) -> io::Result<(u8, Vec<u8>)> {
    let mut head = [0u8; 5];
    socket.read_exact(&mut head)?;
    let [kind, a, b, c, d] = head;
    let length = u32::from_be_bytes([a, b, c, d]);
    if length > LONGEST {
        return Err(io::Error::other("that piece is too long"));
    }
    let mut bytes = vec![0; length as usize];
    socket.read_exact(&mut bytes)?;
    Ok((kind, bytes))
}

#[cfg(test)]
mod tests;
