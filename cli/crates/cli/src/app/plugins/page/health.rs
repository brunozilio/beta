use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(3);
const STATUS_LINE: u64 = 12;

fn reached(address: &str) -> Option<(SocketAddr, String, String)> {
    let rest = address.strip_prefix("http://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let socket = host
        .to_socket_addrs()
        .ok()?
        .find(|each| each.ip().is_loopback())?;
    Some((socket, host.to_string(), format!("/{path}")))
}

fn status(address: &str) -> Option<u16> {
    let (socket, host, path) = reached(address)?;
    let mut stream = TcpStream::connect_timeout(&socket, WAIT).ok()?;
    stream.set_read_timeout(Some(WAIT)).ok()?;
    stream.set_write_timeout(Some(WAIT)).ok()?;
    let request = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;
    let mut first = String::new();
    let _ = stream.take(STATUS_LINE).read_to_string(&mut first);
    first.split(' ').nth(1)?.trim().parse().ok()
}

pub fn answers(address: &str) -> bool {
    status(address).is_some_and(|status| status < 500)
}

#[cfg(test)]
mod tests;
