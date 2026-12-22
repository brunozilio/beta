use std::io::{Read, Write};
use std::net::TcpStream;

const TEXT: (&str, &str) = ("Content-Type", "text/plain; charset=utf-8");

#[derive(PartialEq)]
pub(crate) enum Stage {
    Waiting,
    Streaming,
    Finished,
}

pub struct Responder {
    pub(crate) socket: TcpStream,
    pub(crate) stage: Stage,
}

impl Responder {
    pub fn send(
        &mut self,
        status: u16,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<(), String> {
        let length = body.len().to_string();
        self.start(
            status,
            headers,
            ("Content-Length", &length),
            Stage::Finished,
        )?;
        self.write(body)
    }

    pub fn text(&mut self, status: u16, text: &str) -> Result<(), String> {
        self.send(status, &[TEXT], text.as_bytes())
    }

    pub fn pipe(
        &mut self,
        status: u16,
        headers: &[(&str, &str)],
        length: u64,
        source: &mut dyn Read,
    ) -> Result<(), String> {
        let length = length.to_string();
        self.start(
            status,
            headers,
            ("Content-Length", &length),
            Stage::Finished,
        )?;
        std::io::copy(source, &mut self.socket)
            .map(|_| ())
            .map_err(|e| format!("the client went away: {e}"))
    }

    pub fn upgrade(&mut self, headers: &[(&str, &str)]) -> Result<TcpStream, String> {
        if self.stage != Stage::Waiting {
            return Err("the reply was already started".to_string());
        }
        let mut head = String::from("HTTP/1.1 101 Switching Protocols\r\n");
        for (key, value) in headers {
            if value.contains(['\r', '\n']) || key.contains(['\r', '\n', ':']) {
                return Err(format!("header {key} has a line break; remove it"));
            }
            head.push_str(&format!("{key}: {value}\r\n"));
        }
        head.push_str("\r\n");
        self.stage = Stage::Finished;
        self.write(head.as_bytes())?;
        self.kept()
    }

    pub fn take(&mut self) -> Result<TcpStream, String> {
        if self.stage != Stage::Waiting {
            return Err("the reply was already started".to_string());
        }
        self.stage = Stage::Finished;
        self.kept()
    }

    fn kept(&self) -> Result<TcpStream, String> {
        let socket = self
            .socket
            .try_clone()
            .map_err(|e| format!("cannot keep the connection: {e}"))?;
        socket
            .set_read_timeout(None)
            .and_then(|_| socket.set_write_timeout(None))
            .map_err(|e| format!("cannot keep the connection: {e}"))?;
        Ok(socket)
    }

    pub fn begin(&mut self, status: u16, headers: &[(&str, &str)]) -> Result<(), String> {
        self.start(
            status,
            headers,
            ("Transfer-Encoding", "chunked"),
            Stage::Streaming,
        )
    }

    pub fn chunk(&mut self, data: &[u8]) -> Result<(), String> {
        if self.stage != Stage::Streaming {
            return Err("call begin before chunk".to_string());
        }
        if data.is_empty() {
            return Ok(());
        }
        self.write(format!("{:x}\r\n", data.len()).as_bytes())?;
        self.write(data)?;
        self.write(b"\r\n")
    }

    pub fn end(&mut self) -> Result<(), String> {
        if self.stage != Stage::Streaming {
            return Ok(());
        }
        self.stage = Stage::Finished;
        self.write(b"0\r\n\r\n")
    }

    fn start(
        &mut self,
        status: u16,
        headers: &[(&str, &str)],
        framing: (&str, &str),
        next: Stage,
    ) -> Result<(), String> {
        if self.stage != Stage::Waiting {
            return Err("the reply was already started".to_string());
        }
        let mut head = format!("HTTP/1.1 {status} {}\r\n", reason(status));
        for (key, value) in headers.iter().chain([&framing]) {
            if value.contains(['\r', '\n']) || key.contains(['\r', '\n', ':']) {
                return Err(format!("header {key} has a line break; remove it"));
            }
            head.push_str(&format!("{key}: {value}\r\n"));
        }
        head.push_str("Connection: close\r\n\r\n");
        self.stage = next;
        self.write(head.as_bytes())
    }

    fn write(&mut self, data: &[u8]) -> Result<(), String> {
        self.socket
            .write_all(data)
            .map_err(|e| format!("the client went away: {e}"))
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Status",
    }
}
