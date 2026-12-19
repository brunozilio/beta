use super::*;
use ports::Callback as _;
use std::io::{Read, Write};

fn callback() -> Callback {
    Callback::new(Duration::from_secs(5))
}

fn impatient() -> Callback {
    Callback::new(Duration::from_secs(2))
}

fn visit(port: u16, target: &str, host: &str) -> thread::JoinHandle<String> {
    let target = target.to_string();
    let host = host.to_string();
    thread::spawn(move || {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the listener is up");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("the timeout is set");
        let request = format!("GET {target} HTTP/1.1\r\nHost: {host}\r\n\r\n");
        stream
            .write_all(request.as_bytes())
            .expect("the request is sent");
        let mut reply = String::new();
        let _ = stream.read_to_string(&mut reply);
        reply
    })
}

#[test]
fn a_cancelled_sign_in_stops_waiting_and_frees_its_port() {
    let callback = callback();
    let listening = callback.listen(0, "/cb").unwrap();
    assert!(TcpListener::bind(("127.0.0.1", listening.port)).is_err());
    thread::scope(|scope| {
        let waiting = scope.spawn(|| callback.next(listening.listener, "s1", &[]));
        thread::sleep(Duration::from_millis(50));
        callback.cancel(true);
        assert!(callback.cancelled());
        let error = waiting.join().unwrap().unwrap_err();
        assert!(error.contains("cancelled"), "{error}");
    });
    assert!(callback.lock().unwrap().listeners.is_empty());
    assert!(
        callback
            .next(listening.listener, "s1", &[])
            .unwrap_err()
            .contains("cancelled")
    );
    callback.cancel(false);
    assert!(!callback.cancelled());
    assert!(callback.listen(0, "/cb").is_ok());
}

#[test]
fn a_cancel_racing_the_start_of_a_wait_always_reads_as_cancelled() {
    for _ in 0..200 {
        let callback = callback();
        let listening = callback.listen(0, "/cb").unwrap();
        thread::scope(|scope| {
            let waiting = scope.spawn(|| callback.next(listening.listener, "s1", &[]));
            callback.cancel(true);
            let error = waiting.join().unwrap().unwrap_err();
            assert!(error.contains("cancelled"), "{error}");
        });
    }
}

#[test]
fn listen_binds_loopback_and_names_the_redirect() {
    let callback = callback();
    let listening = callback.listen(0, "/cb").unwrap();
    assert_ne!(listening.port, 0);
    assert_eq!(
        listening.redirect,
        format!("http://localhost:{}/cb", listening.port)
    );
    let (socket, _) = callback
        .lock()
        .unwrap()
        .listener(listening.listener)
        .unwrap();
    assert!(socket.local_addr().unwrap().ip().is_loopback());
    assert!(callback.listen(0, "cb").is_err());
    assert!(callback.listen(0, "/a b").is_err());
}

#[test]
fn a_redirect_with_the_right_state_arrives_and_is_answered_once() {
    let callback = callback();
    let listening = callback.listen(0, "/cb").unwrap();
    let client = visit(
        listening.port,
        "/cb?code=a%20b%2Bc&state=S1",
        "localhost:1455",
    );
    let arrival = callback.next(listening.listener, "S1", &[]).unwrap();
    assert_eq!(
        (arrival.path.as_str(), arrival.query.as_str()),
        ("/cb", "code=a%20b%2Bc&state=S1")
    );
    assert_eq!(callback.code(arrival.answer).unwrap(), "a b+c");
    callback.finish(arrival.answer, None).unwrap();
    assert!(client.join().unwrap().contains("Signed in"));
    assert!(callback.finish(arrival.answer, None).is_err());
    assert!(callback.code(arrival.answer).is_err());
}

#[test]
fn a_wrong_state_is_refused_and_the_right_one_still_gets_through() {
    let callback = callback();
    let listening = callback.listen(0, "/cb").unwrap();
    let port = listening.port;
    let arrival = thread::scope(|scope| {
        let waiting = scope.spawn(|| callback.next(listening.listener, "S1", &[]));
        let wrong = visit(port, "/cb?code=evil&state=nope", "127.0.0.1")
            .join()
            .unwrap();
        let missing = visit(port, "/cb?code=evil", "127.0.0.1").join().unwrap();
        assert!(wrong.starts_with("HTTP/1.1 400") && missing.starts_with("HTTP/1.1 400"));
        let right = visit(port, "/cb?code=good&state=S1", "127.0.0.1");
        let arrival = waiting.join().unwrap().unwrap();
        assert_eq!(callback.code(arrival.answer).unwrap(), "good");
        callback.finish(arrival.answer, None).unwrap();
        assert!(right.join().unwrap().starts_with("HTTP/1.1 200"));
        arrival
    });
    assert!(callback.finish(arrival.answer, None).is_err());
}

#[test]
fn only_wrong_states_end_in_a_timeout_and_other_listed_paths_are_accepted() {
    let callback = impatient();
    let listening = callback.listen(0, "/cb").unwrap();
    let _ = visit(listening.port, "/cb?code=x&state=nope", "localhost");
    let error = callback.next(listening.listener, "S1", &[]).unwrap_err();
    assert!(error.contains("timed out"));
    let refused = visit(listening.port, "/other?state=S1", "localhost");
    assert!(callback.next(listening.listener, "S1", &[]).is_err());
    assert!(refused.join().unwrap().starts_with("HTTP/1.1 404"));
    let _ = visit(
        listening.port,
        "/other?login_option=awsidc&state=S1",
        "localhost",
    );
    let arrival = callback
        .next(listening.listener, "S1", &["/other"])
        .unwrap();
    assert_eq!(arrival.path, "/other");
    let _ = visit(listening.port, "/other?login_option=awsidc", "localhost");
    let unstated = callback
        .next(listening.listener, "S1", &["/other"])
        .unwrap();
    assert_eq!(unstated.query, "login_option=awsidc");
    let wrong = visit(listening.port, "/other?state=nope", "localhost");
    assert!(
        callback
            .next(listening.listener, "S1", &["/other"])
            .is_err()
    );
    assert!(wrong.join().unwrap().starts_with("HTTP/1.1 400"));
    let bare = visit(listening.port, "/cb?code=x", "localhost");
    assert!(
        callback
            .next(listening.listener, "S1", &["/other"])
            .is_err()
    );
    assert!(bare.join().unwrap().starts_with("HTTP/1.1 400"));
    assert!(callback.next(listening.listener, "", &[]).is_err());
    assert!(callback.next(99, "S1", &[]).is_err());
}

#[test]
fn foreign_hosts_other_paths_and_other_methods_are_not_answered_as_a_sign_in() {
    let callback = impatient();
    let listening = callback.listen(0, "/cb").unwrap();
    let foreign = visit(listening.port, "/cb?code=x&state=S1", "evil.example");
    let other = visit(listening.port, "/favicon.ico", "localhost");
    assert!(callback.next(listening.listener, "S1", &[]).is_err());
    assert!(foreign.join().unwrap().starts_with("HTTP/1.1 400"));
    assert!(other.join().unwrap().starts_with("HTTP/1.1 404"));
}

#[test]
fn redirect_sends_the_browser_on_and_finish_escapes_the_error() {
    let callback = callback();
    let listening = callback.listen(0, "/cb").unwrap();
    let first = visit(listening.port, "/cb?code=a&state=S", "localhost");
    let one = callback.next(listening.listener, "S", &[]).unwrap();
    assert!(
        callback
            .redirect(one.answer, "javascript:alert(1)")
            .is_err()
    );
    callback
        .redirect(one.answer, "https://example.com/done")
        .unwrap();
    assert!(
        first
            .join()
            .unwrap()
            .contains("location: https://example.com/done")
    );
    let second = visit(listening.port, "/cb?error=denied&state=S", "localhost");
    let two = callback.next(listening.listener, "S", &[]).unwrap();
    assert!(callback.code(two.answer).is_err());
    callback.finish(two.answer, Some("<b>bad</b>")).unwrap();
    let page = second.join().unwrap();
    assert!(page.contains("&lt;b&gt;bad&lt;/b&gt;") && !page.contains("<b>"));
}

fn sent(port: u16, request: String) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the listener is up");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("the timeout is set");
        stream
            .write_all(request.as_bytes())
            .expect("the request is sent");
        let mut reply = String::new();
        let _ = stream.read_to_string(&mut reply);
        reply
    })
}

fn request(method: &str, path: &str, origin: &str, body: &str) -> String {
    format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nOrigin: {origin}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

#[test]
fn a_token_is_taken_only_from_the_page_of_the_service_being_connected() {
    let callback = callback();
    let listening = callback.listen(0, "/sonarlint/api/token").unwrap();
    let handoff = Handoff {
        origin: "https://sonar.test".to_string(),
        status: "/sonarlint/api/status".to_string(),
        told: r#"{"ideName":"demo"}"#.to_string(),
        path: "/sonarlint/api/token".to_string(),
    };
    let port = listening.port;
    let visitor = thread::spawn(move || {
        let ask = |method: &str, path: &str, origin: &str, body: &str| {
            let request = request(method, path, origin, body);
            sent(port, request).join().expect("the visit ends")
        };
        [
            ask("OPTIONS", "/sonarlint/api/token", "https://sonar.test", ""),
            ask("GET", "/sonarlint/api/status", "https://sonar.test", ""),
            ask(
                "POST",
                "/sonarlint/api/token",
                "https://evil.test",
                r#"{"token":"stolen"}"#,
            ),
            ask(
                "POST",
                "/sonarlint/api/token",
                "https://sonar.test",
                r#"{"token":"squ_1"}"#,
            ),
        ]
    });
    let body = callback.handed(listening.listener, &handoff).unwrap();
    assert_eq!(body, r#"{"token":"squ_1"}"#);
    let [preflight, status, refused, taken] = visitor.join().unwrap();
    assert!(preflight.starts_with("HTTP/1.1 200"), "{preflight}");
    assert!(preflight.contains("access-control-allow-private-network: true"));
    assert!(preflight.contains("access-control-allow-origin: https://sonar.test"));
    assert!(status.starts_with("HTTP/1.1 200") && status.ends_with(r#"{"ideName":"demo"}"#));
    assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
    assert!(taken.starts_with("HTTP/1.1 200"), "{taken}");
}

fn fetched(port: u16, target: &str, headers: &str) -> thread::JoinHandle<String> {
    sent(
        port,
        format!("GET {target} HTTP/1.1\r\nHost: localhost\r\n{headers}\r\n"),
    )
}

#[test]
fn a_page_that_fetches_or_frames_the_callback_is_refused_and_a_navigation_gets_through() {
    let callback = impatient();
    let listening = callback.listen(0, "/cb").unwrap();
    let port = listening.port;
    let fetch =
        "Sec-Fetch-Site: cross-site\r\nSec-Fetch-Mode: no-cors\r\nSec-Fetch-Dest: image\r\n";
    let image = fetched(port, "/other?login_option=awsidc", fetch);
    let frame = "Sec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: iframe\r\n";
    let framed = fetched(port, "/cb?code=x&state=S1", frame);
    let waited = callback.next(listening.listener, "S1", &["/other"]);
    assert!(waited.unwrap_err().contains("timed out"));
    assert!(image.join().unwrap().starts_with("HTTP/1.1 400"));
    assert!(framed.join().unwrap().starts_with("HTTP/1.1 400"));
    let tab =
        "Sec-Fetch-Site: cross-site\r\nSec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: document\r\n";
    let _ = fetched(port, "/cb?code=real&state=S1", tab);
    let arrival = callback
        .next(listening.listener, "S1", &["/other"])
        .unwrap();
    assert_eq!(arrival.query, "code=real&state=S1");
}

#[test]
fn a_visitor_that_trickles_its_request_is_dropped_after_one_deadline_for_the_whole_head() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let slow = thread::spawn(move || {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        for byte in b"GET /cb HTTP/1.1\r\nHost: localhost\r\n" {
            if stream.write_all(&[*byte]).is_err() {
                return;
            }
            thread::sleep(Duration::from_millis(40));
        }
    });
    let (mut stream, _) = listener.accept().unwrap();
    let began = Instant::now();
    let head = visit::read_head_within(&mut stream, Duration::from_millis(300));
    assert_eq!(head, None);
    assert!(began.elapsed() < Duration::from_secs(1));
    drop(stream);
    slow.join().unwrap();
}

#[test]
fn an_address_pasted_by_hand_answers_the_sign_in_like_the_browser() {
    let callback = callback();
    let listening = callback.listen(0, "/cb").unwrap();
    let at = format!("localhost:{}/cb", listening.port);
    thread::scope(|scope| {
        let waiting = scope.spawn(|| callback.next(listening.listener, "s1", &[]));
        let wrong = callback.pasted(&format!("http://{at}?code=c&state=other"));
        assert!(wrong.unwrap_err().contains("not from this sign-in"));
        callback
            .pasted(&format!(" http://{at}?code=a%2Fb&state=s1#_ \n"))
            .unwrap();
        let arrival = waiting.join().unwrap().unwrap();
        assert_eq!(callback.code(arrival.answer).unwrap(), "a/b");
        callback.finish(arrival.answer, None).unwrap();
    });
}

#[test]
fn an_address_of_anything_but_this_sign_in_is_never_visited() {
    let callback = callback();
    let other = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    other.set_nonblocking(true).unwrap();
    let port = other.local_addr().unwrap().port();
    callback.listen(0, "/cb").unwrap();
    for address in [
        format!("http://localhost:{port}/cb?code=c&state=s1"),
        format!("http://example.com:{port}/cb"),
        format!("http://localhost:{port}/cb?code=a\r\nx: y"),
        format!("https://localhost:{port}/cb"),
        "http://localhost/cb".to_string(),
        String::new(),
    ] {
        assert!(callback.pasted(&address).is_err(), "{address}");
    }
    assert!(other.accept().is_err());
}
