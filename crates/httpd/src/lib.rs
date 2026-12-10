use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub mod files;

const IDLE: Duration = Duration::from_secs(30);
const LINGER: Duration = Duration::from_millis(500);
const MAX_HEAD: usize = 16 * 1024;
const MAX_BODY: usize = 32 * 1024 * 1024;
const TEXT: (&str, &str) = ("Content-Type", "text/plain; charset=utf-8");

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(PartialEq)]
enum Stage {
    Waiting,
    Streaming,
    Finished,
}

pub struct Responder {
    socket: TcpStream,
    stage: Stage,
}

pub type Handler = Arc<dyn Fn(&Request, &mut Responder) -> Result<(), String> + Send + Sync>;

pub struct Server {
    pub port: u16,
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
}

struct Refusal {
    status: u16,
    text: String,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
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

impl Server {
    pub fn stop(self) {
        self.stop.store(true, Ordering::SeqCst);
        for _ in &self.workers {
            let _ = TcpStream::connect_timeout(&self.address, IDLE);
        }
        self.wait();
    }

    pub fn wait(self) {
        for worker in self.workers {
            let _ = worker.join();
        }
    }
}

pub fn serve(address: &str, workers: usize, handler: Handler) -> Result<Server, String> {
    let listener = TcpListener::bind(address)
        .map_err(|e| format!("cannot listen on {address}: {e}. Pick a free address."))?;
    let bound = listener
        .local_addr()
        .map_err(|e| format!("cannot read the address of {address}: {e}"))?;
    let listener = Arc::new(listener);
    let stop = Arc::new(AtomicBool::new(false));
    let workers = (0..workers.max(1))
        .map(|_| {
            let (listener, stop, handler) = (listener.clone(), stop.clone(), handler.clone());
            thread::spawn(move || work(&listener, &stop, &handler))
        })
        .collect();
    Ok(Server {
        port: bound.port(),
        address: reachable(bound),
        stop,
        workers,
    })
}

fn reachable(bound: SocketAddr) -> SocketAddr {
    let ip = match bound.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    SocketAddr::new(ip, bound.port())
}

fn work(listener: &TcpListener, stop: &AtomicBool, handler: &Handler) {
    loop {
        let accepted = listener.accept();
        if stop.load(Ordering::SeqCst) {
            return;
        }
        match accepted {
            Ok((socket, _)) => answer(socket, handler),
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

fn answer(socket: TcpStream, handler: &Handler) {
    let timed = socket
        .set_read_timeout(Some(IDLE))
        .and_then(|_| socket.set_write_timeout(Some(IDLE)));
    if timed.is_err() {
        return;
    }
    let mut responder = Responder {
        socket,
        stage: Stage::Waiting,
    };
    let outcome = read_request(&mut responder.socket).and_then(|request| {
        handler(&request, &mut responder).map_err(|text| Refusal { status: 500, text })
    });
    match outcome {
        Ok(()) if responder.stage == Stage::Waiting => {
            let _ = responder.text(500, "the server sent no reply; report this");
        }
        Ok(()) => {
            let _ = responder.end();
        }
        Err(refusal) if responder.stage == Stage::Waiting => {
            let _ = responder.text(refusal.status, &refusal.text);
            drain(&mut responder.socket);
        }
        Err(_) => {}
    }
}

fn drain(socket: &mut TcpStream) {
    let ready = socket
        .shutdown(Shutdown::Write)
        .and_then(|_| socket.set_read_timeout(Some(LINGER)));
    if ready.is_err() {
        return;
    }
    let mut buffer = [0u8; 4096];
    let mut left = MAX_HEAD * 4;
    while left > 0 {
        match socket.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(n) => left = left.saturating_sub(n),
        }
    }
}

fn read_request(socket: &mut TcpStream) -> Result<Request, Refusal> {
    let (head, mut body) = read_head(socket)?;
    let mut request = parse_head(&head)?;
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
        let _ = socket.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    let have = body.len().min(length);
    body.resize(length, 0);
    socket
        .read_exact(&mut body[have..])
        .map_err(|_| refuse(400, "the body ended early; send it again"))?;
    request.body = body;
    Ok(request)
}

fn read_head(socket: &mut TcpStream) -> Result<(String, Vec<u8>), Refusal> {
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

fn parse_head(head: &str) -> Result<Request, Refusal> {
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
    })
}

fn refuse(status: u16, text: &str) -> Refusal {
    Refusal {
        status,
        text: text.to_string(),
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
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

#[cfg(test)]
mod tests {
    use super::{Handler, Request, Responder, serve};
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::Arc;
    use std::thread;

    fn echo() -> Handler {
        Arc::new(
            |request: &Request, responder: &mut Responder| match request.path.as_str() {
                "/echo" => {
                    let kind = request.header("content-type").unwrap_or("none");
                    let text = format!(
                        "{} {} {} {}",
                        request.method,
                        request.query,
                        kind,
                        String::from_utf8_lossy(&request.body)
                    );
                    responder.send(200, &[("X-Kind", "echo")], text.as_bytes())
                }
                "/stream" => {
                    responder.begin(200, &[("Content-Type", "text/event-stream")])?;
                    responder.chunk(b"data: one\n\n")?;
                    responder.chunk(b"data: two\n\n")
                }
                "/fail" => Err("it broke; try again".to_string()),
                "/late" => {
                    responder.begin(200, &[])?;
                    responder.chunk(b"part")?;
                    Err("lost upstream".to_string())
                }
                "/silent" => Ok(()),
                "/split" => responder.send(200, &[("X-Bad", "a\r\nb")], b""),
                _ => responder.text(404, "not found"),
            },
        )
    }

    fn exchange(port: u16, raw: &[u8]) -> String {
        let mut socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
        socket.write_all(raw).unwrap();
        let mut reply = Vec::new();
        socket.read_to_end(&mut reply).unwrap();
        String::from_utf8_lossy(&reply).into_owned()
    }

    #[test]
    fn hands_the_request_to_the_handler_and_sends_its_reply() {
        let server = serve("127.0.0.1:0", 2, echo()).unwrap();
        let reply = exchange(
            server.port,
            b"POST /echo?a=1 HTTP/1.1\r\nHost: x\r\nContent-Type: text/plain\r\nContent-Length: 5\r\n\r\nhello",
        );
        assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(reply.contains("X-Kind: echo\r\n"));
        assert!(reply.contains("Content-Length: 25\r\n"));
        assert!(reply.ends_with("\r\n\r\nPOST a=1 text/plain hello"));
        server.stop();
    }

    #[test]
    fn reads_a_body_that_arrives_after_the_headers() {
        let server = serve("127.0.0.1:0", 1, echo()).unwrap();
        let mut socket = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        socket
            .write_all(b"POST /echo HTTP/1.1\r\nExpect: 100-continue\r\nContent-Length: 4\r\n\r\n")
            .unwrap();
        let mut interim = [0u8; 25];
        socket.read_exact(&mut interim).unwrap();
        assert_eq!(&interim, b"HTTP/1.1 100 Continue\r\n\r\n");
        socket.write_all(b"late").unwrap();
        let mut reply = String::new();
        socket.read_to_string(&mut reply).unwrap();
        assert!(reply.ends_with("POST  none late"));
        server.stop();
    }

    #[test]
    fn an_upgraded_connection_outlives_the_handler() {
        let handler: Handler = Arc::new(|_request: &Request, responder: &mut Responder| {
            let mut socket = responder.upgrade(&[("Upgrade", "echo")])?;
            thread::spawn(move || {
                let mut byte = [0u8; 1];
                while socket.read_exact(&mut byte).is_ok() {
                    let _ = socket.write_all(&byte);
                }
            });
            Ok(())
        });
        let server = serve("127.0.0.1:0", 1, handler).unwrap();
        let mut client = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        client.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        let mut head = [0u8; 51];
        client.read_exact(&mut head).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&head),
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: echo\r\n\r\n"
        );
        client.write_all(b"hi").unwrap();
        let mut echoed = [0u8; 2];
        client.read_exact(&mut echoed).unwrap();
        assert_eq!(&echoed, b"hi");
    }

    #[test]
    fn streams_chunks_and_closes_the_stream() {
        let server = serve("127.0.0.1:0", 1, echo()).unwrap();
        let reply = exchange(server.port, b"GET /stream HTTP/1.1\r\n\r\n");
        assert!(reply.contains("Transfer-Encoding: chunked\r\n"));
        assert!(reply.ends_with("b\r\ndata: one\n\n\r\nb\r\ndata: two\n\n\r\n0\r\n\r\n"));
        server.stop();
    }

    #[test]
    fn turns_a_handler_error_into_a_500_with_its_text() {
        let server = serve("127.0.0.1:0", 1, echo()).unwrap();
        let reply = exchange(server.port, b"GET /fail HTTP/1.1\r\n\r\n");
        assert!(reply.starts_with("HTTP/1.1 500 Internal Server Error\r\n"));
        assert!(reply.ends_with("it broke; try again"));
        let silent = exchange(server.port, b"GET /silent HTTP/1.1\r\n\r\n");
        assert!(silent.starts_with("HTTP/1.1 500 "));
        server.stop();
    }

    #[test]
    fn leaves_a_broken_stream_without_its_final_chunk() {
        let server = serve("127.0.0.1:0", 1, echo()).unwrap();
        let reply = exchange(server.port, b"GET /late HTTP/1.1\r\n\r\n");
        assert!(reply.ends_with("4\r\npart\r\n"));
        server.stop();
    }

    #[test]
    fn refuses_requests_it_cannot_read() {
        let server = serve("127.0.0.1:0", 1, echo()).unwrap();
        let port = server.port;
        let chunked = exchange(
            port,
            b"POST /echo HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
        );
        assert!(chunked.starts_with("HTTP/1.1 411 "));
        let huge = exchange(
            port,
            b"POST /echo HTTP/1.1\r\nContent-Length: 99999999999\r\n\r\n",
        );
        assert!(huge.starts_with("HTTP/1.1 413 "));
        let garbled = exchange(port, b"nonsense\r\n\r\n");
        assert!(garbled.starts_with("HTTP/1.1 400 "));
        let absolute = exchange(port, b"GET http://x/ HTTP/1.1\r\n\r\n");
        assert!(absolute.starts_with("HTTP/1.1 400 "));
        let long = format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(20000));
        assert!(exchange(port, long.as_bytes()).starts_with("HTTP/1.1 431 "));
        server.stop();
    }

    #[test]
    fn refuses_a_reply_header_with_a_line_break() {
        let server = serve("127.0.0.1:0", 1, echo()).unwrap();
        let reply = exchange(server.port, b"GET /split HTTP/1.1\r\n\r\n");
        assert!(reply.starts_with("HTTP/1.1 500 "));
        assert!(!reply.contains("\r\nb"));
        server.stop();
    }

    #[test]
    fn says_what_to_do_when_the_address_is_taken() {
        let server = serve("127.0.0.1:0", 1, echo()).unwrap();
        let taken = format!("127.0.0.1:{}", server.port);
        let error = serve(&taken, 1, echo()).err().unwrap();
        assert!(error.contains("Pick a free address"));
        server.stop();
    }
}
