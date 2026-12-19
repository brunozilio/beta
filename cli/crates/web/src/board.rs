use crate::site::{GUARDS, Site, entry, refuse};
use access::{Permission, Principal};
use httpd::{Request, Responder};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

pub type Board = Arc<dyn Fn(bool) -> Option<u16> + Send + Sync>;

const SILENT: &str = "the board is not answering; reload the page";
const HEAD: usize = 16 * 1024;
const PIECE: usize = 16 * 1024;
const CHECKED: Duration = Duration::from_secs(5);
const STUCK: Duration = Duration::from_secs(30);
const OWN: [&str; 2] = ["/own/", "/sessions"];
const DROPPED: [&str; 4] = [
    "cache-control",
    "connection",
    "keep-alive",
    "content-security-policy",
];
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; font-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

fn asked(request: &Request, port: u16) -> Vec<u8> {
    let query = match request.query.as_str() {
        "" => String::new(),
        query => format!("?{query}"),
    };
    let mut head = format!(
        "{} {}{query} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: {}\r\n",
        request.method,
        request.path,
        request.body.len()
    );
    for name in ["Content-Type", "Accept"] {
        if let Some(value) = request.header(name) {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
    }
    head.push_str("\r\n");
    [head.as_bytes(), &request.body].concat()
}

fn head(board: &mut TcpStream) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut seen = Vec::new();
    let mut piece = [0u8; 4096];
    loop {
        if let Some(end) = seen.windows(4).position(|four| four == b"\r\n\r\n") {
            let rest = seen.split_off(end + 4);
            return Some((seen, rest));
        }
        match board.read(&mut piece) {
            Ok(read) if read > 0 && seen.len() < HEAD => seen.extend_from_slice(&piece[..read]),
            _ => return None,
        }
    }
}

fn guarded(head: &[u8]) -> String {
    let text = String::from_utf8_lossy(head);
    let mut lines = text.trim_end().split("\r\n");
    let mut told = format!("{}\r\n", lines.next().unwrap_or_default());
    let passes = |line: &&str| {
        let name = line.split(':').next().unwrap_or("").to_ascii_lowercase();
        !DROPPED.contains(&name.as_str())
    };
    for line in lines.filter(passes) {
        told.push_str(&format!("{line}\r\n"));
    }
    for (name, value) in GUARDS {
        let value = if name == "Content-Security-Policy" {
            POLICY
        } else {
            value
        };
        told.push_str(&format!("{name}: {value}\r\n"));
    }
    told.push_str("Connection: close\r\n\r\n");
    told
}

fn relayed(mut board: TcpStream, mut person: TcpStream, asked: &[u8], stays: impl Fn() -> bool) {
    let sent = board.write_all(asked).ok();
    let Some((head, rest)) = sent.and_then(|()| head(&mut board)) else {
        let length = SILENT.len();
        let told = format!(
            "HTTP/1.1 502 Bad Gateway\r\nContent-Type: text/plain\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{SILENT}"
        );
        let _ = person.write_all(told.as_bytes());
        return;
    };
    let begun = person.write_all(guarded(&head).as_bytes());
    if begun.and_then(|()| person.write_all(&rest)).is_ok() {
        copied(board, person, stays);
    }
}

fn copied(mut board: TcpStream, mut person: TcpStream, stays: impl Fn() -> bool) {
    let mut piece = [0u8; PIECE];
    let mut checked = Instant::now();
    while let Ok(read) = board.read(&mut piece) {
        if read == 0 || person.write_all(&piece[..read]).is_err() {
            return;
        }
        if checked.elapsed() >= CHECKED {
            if !stays() {
                return;
            }
            checked = Instant::now();
        }
    }
}

impl Site {
    pub(crate) fn shows(&self, person: &Principal) -> bool {
        let board = self.board.as_ref().and_then(|board| board(false));
        person.may(Permission::Manage) && board.is_some()
    }

    pub(crate) fn boards(&self, path: &str, request: &Request) -> bool {
        let own = OWN.iter().any(|own| path.starts_with(own));
        !own && self.board.is_some()
            && self
                .inside(request)
                .is_some_and(|person| self.shows(&person))
    }

    pub(crate) fn relay(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        if request.method != "GET" && !self.ours(request) {
            return refuse(responder, 403, "ask from the server's own page");
        }
        let Some((board, port)) = self.reached() else {
            return refuse(responder, 502, SILENT);
        };
        let person = responder.take()?;
        let _ = person.set_write_timeout(Some(STUCK));
        let asked = asked(request, port);
        let (door, entry) = (self.door.clone(), entry(request).map(str::to_string));
        thread::spawn(move || {
            relayed(board, person, &asked, || {
                let inside = entry.as_deref().and_then(|entry| door.inside(entry));
                inside.is_some_and(|person| person.may(Permission::Manage))
            });
        });
        Ok(())
    }

    fn reached(&self) -> Option<(TcpStream, u16)> {
        let board = self.board.as_ref()?;
        let connected = |port: u16| Some((TcpStream::connect(("127.0.0.1", port)).ok()?, port));
        let known = board(false).and_then(connected);
        known.or_else(|| board(true).and_then(connected))
    }
}

#[cfg(test)]
mod tests;
