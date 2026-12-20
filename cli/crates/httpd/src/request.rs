use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv6Addr, TcpStream};
use std::time::{Duration, Instant};

pub(crate) const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 32 * 1024 * 1024;

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub peer: IpAddr,
}

#[derive(Clone, Copy)]
pub(crate) struct Patience {
    pub(crate) idle: Duration,
    pub(crate) head: Duration,
    pub(crate) whole: Duration,
}

pub(crate) struct Refusal {
    pub(crate) status: u16,
    pub(crate) text: String,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn caller(&self) -> Option<IpAddr> {
        caller(self.peer)
    }
}

pub(crate) fn caller(peer: IpAddr) -> Option<IpAddr> {
    match peer.to_canonical() {
        ip if ip.is_loopback() || ip.is_unspecified() => None,
        IpAddr::V6(ip) => {
            let [a, b, c, d, ..] = ip.segments();
            Some(IpAddr::V6(Ipv6Addr::new(a, b, c, d, 0, 0, 0, 0)))
        }
        ip => Some(ip),
    }
}

struct Hurried<'a> {
    socket: &'a mut TcpStream,
    deadline: Instant,
    idle: Duration,
}

impl Read for Hurried<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let left = self.deadline.checked_duration_since(Instant::now());
        let Some(left) = left.filter(|left| !left.is_zero()) else {
            return Err(ErrorKind::TimedOut.into());
        };
        self.socket.set_read_timeout(Some(left.min(self.idle)))?;
        self.socket.read(buffer)
    }
}

pub(crate) fn read_request(
    socket: &mut TcpStream,
    peer: IpAddr,
    patience: Patience,
) -> Result<Request, Refusal> {
    let began = Instant::now();
    let mut hurried = Hurried {
        socket,
        deadline: began + patience.head.min(patience.whole),
        idle: patience.idle,
    };
    let read = read_head(&mut hurried).and_then(|(head, body)| {
        hurried.deadline = began + patience.whole;
        let request = parse_head(&head, peer)?;
        read_body(&mut hurried, request, body)
    });
    let _ = socket.set_read_timeout(Some(patience.idle));
    read
}

fn read_body(
    socket: &mut Hurried,
    mut request: Request,
    mut body: Vec<u8>,
) -> Result<Request, Refusal> {
    if request.header("transfer-encoding").is_some() {
        return Err(refuse(411, "send the body with Content-Length"));
    }
    let length = match request.header("content-length") {
        Some(text) => text
            .trim()
            .parse::<usize>()
            .map_err(|_| refuse(400, "Content-Length must be a number"))?,
        None => 0,
    };
    if length > MAX_BODY {
        return Err(refuse(413, "the body is over 32 MiB; send less"));
    }
    if request.header("expect").is_some() && body.len() < length {
        let _ = socket.socket.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    let have = body.len().min(length);
    body.resize(length, 0);
    socket
        .read_exact(&mut body[have..])
        .map_err(|_| refuse(408, "the body ended early or took too long; send it again"))?;
    request.body = body;
    Ok(request)
}

fn read_head(socket: &mut Hurried) -> Result<(String, Vec<u8>), Refusal> {
    let mut seen = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        let end = seen.windows(4).position(|w| w == b"\r\n\r\n");
        if end.unwrap_or(seen.len()) > MAX_HEAD {
            return Err(refuse(431, "the request headers are over 16 KiB"));
        }
        if let Some(end) = end {
            let rest = seen.split_off(end + 4);
            return Ok((String::from_utf8_lossy(&seen).into_owned(), rest));
        }
        match socket.read(&mut buffer) {
            Ok(0) | Err(_) => return Err(refuse(400, "the request ended before its headers")),
            Ok(n) => seen.extend_from_slice(&buffer[..n]),
        }
    }
}

fn parse_head(head: &str, peer: IpAddr) -> Result<Request, Refusal> {
    let mut lines = head.split("\r\n");
    let mut parts = lines.next().unwrap_or("").split(' ');
    let (Some(method), Some(target), Some(_)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(refuse(
            400,
            "the request line must be METHOD TARGET VERSION",
        ));
    };
    if !target.starts_with('/') {
        return Err(refuse(400, "the request target must start with /"));
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
        .collect();
    Ok(Request {
        method: method.to_string(),
        path: path.to_string(),
        query: query.to_string(),
        headers,
        body: Vec::new(),
        peer,
    })
}

fn refuse(status: u16, text: &str) -> Refusal {
    Refusal {
        status,
        text: text.to_string(),
    }
}
