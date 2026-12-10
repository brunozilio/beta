use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub mod files;
mod request;
mod responder;

pub use request::Request;
use request::{MAX_HEAD, Refusal, read_request};
pub use responder::Responder;
use responder::Stage;

const IDLE: Duration = Duration::from_secs(30);
const LINGER: Duration = Duration::from_millis(500);

pub type Handler = Arc<dyn Fn(&Request, &mut Responder) -> Result<(), String> + Send + Sync>;

pub struct Server {
    pub port: u16,
    address: SocketAddr,
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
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
