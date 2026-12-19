use std::io::{self, Write};
use std::net::TcpStream;

pub fn prompt(socket: &TcpStream) {
    let _ = socket.set_nodelay(true);
}

pub fn send(mut socket: impl Write, line: &str) -> io::Result<()> {
    socket.write_all(format!("{line}\n").as_bytes())
}

#[cfg(test)]
mod tests;
