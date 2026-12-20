use super::{Handler, IDLE, Limits, Patience, Request, Responder, serve, serve_within};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

fn limits(head: Duration, whole: Duration, readers: usize) -> Limits {
    Limits {
        patience: Patience {
            idle: IDLE,
            head,
            whole,
        },
        readers,
        each: readers,
    }
}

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
            "/peer" => responder.text(200, &format!("{} {:?}", request.peer, request.caller())),
            "/split" => responder.send(200, &[("X-Bad", "a\r\nb")], b""),
            _ => responder.text(404, "not found"),
        },
    )
}

fn exchange(port: u16, raw: &[u8]) -> String {
    let mut socket = TcpStream::connect(("127.0.0.1", port)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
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

#[test]
fn a_request_that_trickles_in_is_dropped_at_one_deadline_and_frees_its_worker() {
    let patience = Duration::from_millis(300);
    let server = serve_within("127.0.0.1:0", 1, echo(), limits(patience, patience, 8)).unwrap();
    let port = server.port;
    let began = std::time::Instant::now();
    let mut slow = TcpStream::connect(("127.0.0.1", port)).unwrap();
    for byte in b"GET /echo HTTP/1.1\r\nX-Slow: yes" {
        if slow.write_all(&[*byte]).is_err() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(30));
    }
    let mut reply = Vec::new();
    let _ = slow.read_to_end(&mut reply);
    assert!(String::from_utf8_lossy(&reply).starts_with("HTTP/1.1 400 "));
    let served = exchange(port, b"GET /echo?after HTTP/1.1\r\n\r\n");
    assert!(served.starts_with("HTTP/1.1 200 "), "{served}");
    assert!(began.elapsed() < std::time::Duration::from_secs(5));
    server.stop();
}

#[test]
fn a_refused_caller_that_keeps_trickling_cannot_hold_its_worker() {
    let server = serve("127.0.0.1:0", 1, echo()).unwrap();
    let port = server.port;
    let mut slow = TcpStream::connect(("127.0.0.1", port)).unwrap();
    slow.write_all(b"POST /echo HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n")
        .unwrap();
    let trickling = thread::spawn(move || {
        let began = std::time::Instant::now();
        while began.elapsed() < std::time::Duration::from_secs(12) {
            if slow.write_all(b"x").is_err() {
                return;
            }
            thread::sleep(std::time::Duration::from_millis(100));
        }
    });
    thread::sleep(std::time::Duration::from_millis(300));
    let began = std::time::Instant::now();
    let served = exchange(port, b"GET /echo?after HTTP/1.1\r\n\r\n");
    assert!(served.starts_with("HTTP/1.1 200 "), "{served}");
    assert!(began.elapsed() < std::time::Duration::from_secs(5));
    trickling.join().unwrap();
    server.stop();
}

#[test]
fn idle_callers_hold_no_worker_so_a_whole_request_is_served_at_once() {
    let server = serve("127.0.0.1:0", 1, echo()).unwrap();
    let port = server.port;
    let idle: Vec<TcpStream> = (0..8)
        .map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap())
        .collect();
    let mut partial = TcpStream::connect(("127.0.0.1", port)).unwrap();
    partial.write_all(b"GET /echo HTTP/1.1\r\nX-Slow:").unwrap();
    thread::sleep(Duration::from_millis(200));
    let began = Instant::now();
    let served = exchange(port, b"GET /echo?now HTTP/1.1\r\n\r\n");
    assert!(served.starts_with("HTTP/1.1 200 "), "{served}");
    assert!(began.elapsed() < Duration::from_secs(2));
    drop((idle, partial));
    server.stop();
}

#[test]
fn the_headers_have_a_short_deadline_and_the_body_the_whole_one() {
    let (head, whole) = (Duration::from_millis(300), Duration::from_secs(10));
    let server = serve_within("127.0.0.1:0", 1, echo(), limits(head, whole, 8)).unwrap();
    let port = server.port;
    let began = Instant::now();
    let mut slow = TcpStream::connect(("127.0.0.1", port)).unwrap();
    for byte in b"GET /echo HTTP/1.1\r\nX-Slow: yes" {
        if slow.write_all(&[*byte]).is_err() {
            break;
        }
        thread::sleep(Duration::from_millis(30));
    }
    let mut reply = Vec::new();
    let _ = slow.read_to_end(&mut reply);
    assert!(String::from_utf8_lossy(&reply).starts_with("HTTP/1.1 400 "));
    assert!(began.elapsed() < Duration::from_secs(5));
    let mut late = TcpStream::connect(("127.0.0.1", port)).unwrap();
    late.write_all(b"POST /echo HTTP/1.1\r\nContent-Length: 4\r\n\r\n")
        .unwrap();
    thread::sleep(Duration::from_millis(600));
    late.write_all(b"body").unwrap();
    let mut reply = String::new();
    late.read_to_string(&mut reply).unwrap();
    assert!(reply.ends_with("POST  none body"), "{reply}");
    server.stop();
}

#[test]
fn a_caller_past_the_readers_is_turned_away_and_the_next_one_is_served() {
    let patience = Duration::from_secs(10);
    let server = serve_within("127.0.0.1:0", 1, echo(), limits(patience, patience, 2)).unwrap();
    let port = server.port;
    let idle: Vec<TcpStream> = (0..2)
        .map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap())
        .collect();
    thread::sleep(Duration::from_millis(200));
    let mut turned = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut reply = Vec::new();
    let _ = turned.read_to_end(&mut reply);
    assert!(String::from_utf8_lossy(&reply).starts_with("HTTP/1.1 503 "));
    drop(idle);
    thread::sleep(Duration::from_millis(300));
    let served = exchange(port, b"GET /echo?after HTTP/1.1\r\n\r\n");
    assert!(served.starts_with("HTTP/1.1 200 "), "{served}");
    server.stop();
}

#[test]
fn the_handler_learns_the_peer_and_a_loopback_peer_names_no_caller() {
    let server = serve("127.0.0.1:0", 1, echo()).unwrap();
    let reply = exchange(server.port, b"GET /peer HTTP/1.1\r\n\r\n");
    assert!(reply.ends_with("127.0.0.1 None"), "{reply}");
    server.stop();
}
