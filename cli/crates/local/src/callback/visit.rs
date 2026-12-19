use std::io::Read;
use std::net::TcpStream;
use std::time::{Duration, Instant};

const HEAD_LIMIT: usize = 8192;
const BODY_LIMIT: usize = 16_384;
const HEAD_WAIT: Duration = Duration::from_secs(5);
const STATE_REFUSED: &str = "the state does not match this sign-in; start the sign-in again";

pub(super) struct Visit {
    pub(super) method: String,
    pub(super) path: String,
    pub(super) query: String,
    pub(super) host: String,
    pub(super) origin: String,
    pub(super) length: usize,
    pub(super) mode: String,
    pub(super) dest: String,
    pub(super) site: String,
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes
            .get(at + 1..at + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[at], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                at += 1;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn value_of(query: &str, name: &str) -> Option<String> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| decode(key) == name)
        .map(|(_, value)| decode(value))
}

pub(super) fn read_head(stream: &mut TcpStream) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    read_head_within(stream, HEAD_WAIT)
}

pub(super) fn read_head_within(stream: &mut TcpStream, wait: Duration) -> Option<String> {
    let deadline = Instant::now() + wait;
    let mut data = Vec::new();
    let mut byte = [0u8; 1];
    while !data.ends_with(b"\r\n\r\n") && data.len() < HEAD_LIMIT {
        let left = deadline.checked_duration_since(Instant::now())?;
        let left = Some(left).filter(|left| !left.is_zero())?;
        stream.set_read_timeout(Some(left)).ok()?;
        stream.read_exact(&mut byte).ok()?;
        data.push(byte[0]);
    }
    data.ends_with(b"\r\n\r\n")
        .then(|| String::from_utf8_lossy(&data).into_owned())
}

pub(super) fn parse(head: &str) -> Option<Visit> {
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, target) = (first.next()?, first.next()?);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let headers: Vec<(&str, &str)> = lines.filter_map(|line| line.split_once(':')).collect();
    let header = |wanted: &str| {
        let found = headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted));
        found.map_or(String::new(), |(_, value)| value.trim().to_string())
    };
    Some(Visit {
        method: method.to_string(),
        path: path.to_string(),
        query: query.to_string(),
        host: header("host"),
        origin: header("origin"),
        length: header("content-length").parse().unwrap_or(0),
        mode: header("sec-fetch-mode").to_ascii_lowercase(),
        dest: header("sec-fetch-dest").to_ascii_lowercase(),
        site: header("sec-fetch-site").to_ascii_lowercase(),
    })
}

pub(super) fn read_body(stream: &mut TcpStream, length: usize) -> Option<String> {
    if length > BODY_LIMIT {
        return None;
    }
    let mut body = vec![0u8; length];
    stream.read_exact(&mut body).ok()?;
    String::from_utf8(body).ok()
}

pub(super) fn loopback(host: &str) -> bool {
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    ["localhost", "127.0.0.1", "[::1]"].contains(&name)
}

fn navigated(visit: &Visit) -> bool {
    let fits = |given: &str, wanted: &str| given.is_empty() || given == wanted;
    fits(&visit.mode, "navigate") && fits(&visit.dest, "document")
}

pub(super) fn judge(
    visit: &Visit,
    path: &str,
    state: &str,
    others: &[&str],
) -> Result<(), (&'static str, &'static str)> {
    let other = visit.path != path && others.contains(&visit.path.as_str());
    if visit.method != "GET" || (visit.path != path && !other) {
        return Err(("404 Not Found", "Not found."));
    }
    if !loopback(&visit.host) {
        return Err(("400 Bad Request", "Use the address the sign-in gave you."));
    }
    if !navigated(visit) {
        return Err((
            "400 Bad Request",
            "Open the address the sign-in gave you in a browser tab.",
        ));
    }
    let given = value_of(&visit.query, "state").unwrap_or_default();
    if (other && given.is_empty()) || (!given.is_empty() && given == state) {
        Ok(())
    } else {
        Err(("400 Bad Request", STATE_REFUSED))
    }
}
