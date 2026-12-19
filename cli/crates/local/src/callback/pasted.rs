use super::visit::loopback;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const MOST: usize = 6144;
const WAIT: Duration = Duration::from_secs(1);
pub(super) const FOREIGN: &str = "that address is not from this sign-in; copy the whole address the browser ended on, the one that starts with http://localhost";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Visit {
    pub(super) port: u16,
    target: String,
}

pub(super) fn visit(address: &str) -> Result<Visit, String> {
    let address = address.trim();
    let bare = address.strip_prefix("http://").unwrap_or(address);
    let bare = bare.split('#').next().unwrap_or(bare);
    let clean = bare.len() <= MOST && !bare.chars().any(|c| c.is_control() || c.is_whitespace());
    let found = bare.split_once('/').filter(|(host, _)| loopback(host));
    let port = found.and_then(|(host, _)| host.rsplit_once(':')?.1.parse().ok());
    match (clean, found, port) {
        (true, Some((_, target)), Some(port)) => Ok(Visit {
            port,
            target: format!("/{target}"),
        }),
        _ => Err(FOREIGN.to_string()),
    }
}

pub(super) fn deliver(visit: &Visit) -> Result<(), String> {
    let failed = |error: std::io::Error| {
        format!("could not hand over the address: {error}; start the sign-in again")
    };
    let to = SocketAddr::from(([127, 0, 0, 1], visit.port));
    let mut stream = TcpStream::connect_timeout(&to, WAIT).map_err(failed)?;
    stream.set_read_timeout(Some(WAIT)).map_err(failed)?;
    let request = format!(
        "GET {} HTTP/1.1\r\nhost: localhost:{}\r\nconnection: close\r\n\r\n",
        visit.target, visit.port
    );
    stream.write_all(request.as_bytes()).map_err(failed)?;
    let mut status = [0u8; 10];
    match stream.read_exact(&mut status) {
        Ok(()) if status.starts_with(b"HTTP/1.1 4") => Err(FOREIGN.to_string()),
        _ => Ok(()),
    }
}
