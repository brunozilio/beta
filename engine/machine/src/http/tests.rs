use super::*;
use crate::testing::{Server, Step, closed_port};
use ports::Http as _;
use std::time::{Duration, Instant};

fn header(name: &str, value: &str) -> Vec<(String, String)> {
    vec![(name.to_string(), value.to_string())]
}

fn nothing_stays(kind: &str) -> bool {
    let mark = format!("{}-{kind}-{}-", sys::brand::name(), std::process::id());
    let held = || {
        std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().starts_with(&mark))
    };
    let start = Instant::now();
    while held() {
        if start.elapsed() > Duration::from_secs(10) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

#[test]
fn get_returns_the_status_the_body_and_sends_the_headers() {
    let server = Server::start(vec![Server::reply(404, "nothing here")]);
    let reply = Http
        .get(&server.url("/x?a=1"), &header("x-token", "abc"))
        .unwrap();
    assert_eq!((reply.status, reply.body.as_str()), (404, "nothing here"));
    let seen = server.requests().remove(0).to_lowercase();
    assert!(seen.starts_with("get /x?a=1 "));
    assert!(seen.contains("x-token: abc"));
}

#[test]
fn post_sends_the_body_untouched_even_with_quotes_newlines_and_backslashes() {
    let server = Server::start(vec![Server::reply(200, "ok")]);
    let body = "{\"a\": \"line\\n\nnext\ttab \\\" \"}";
    let reply = Http.post(&server.url("/p"), &[], body).unwrap();
    assert_eq!(reply.status, 200);
    assert!(server.requests().remove(0).ends_with(body));
}

#[test]
fn bytes_are_posted_whole_with_nul_and_invalid_text_and_leave_no_file_behind() {
    let server = Server::start(vec![Server::reply(200, "ok")]);
    let body = b"--b\r\nfile\0with\xffbytes\r\n--b--\r\n";
    let reply = Http.post_bytes(&server.url("/u"), &[], body).unwrap();
    assert_eq!(reply.status, 200);
    let seen = server.requests().remove(0);
    assert!(
        seen.ends_with("--b\r\nfile\0with\u{FFFD}bytes\r\n--b--\r\n"),
        "{seen:?}"
    );
    assert!(nothing_stays("upload"));
}

#[test]
fn a_body_too_long_for_one_curl_config_line_goes_through_a_file_left_behind_by_no_one() {
    let server = Server::start(vec![
        Server::reply(200, "ok"),
        vec![Step::send("HTTP/1.1 200 OK\r\n\r\ndata: 1\n\n", 0)],
    ]);
    let body = format!("{{\"text\": \"{}\"}}", "a\\n\"".repeat(100_000));
    let reply = Http.post(&server.url("/p"), &[], &body).unwrap();
    assert_eq!(reply.status, 200);
    let mut seen = String::new();
    Http.stream(&server.url("/s"), &[], &body, &mut |_, bytes| {
        seen.push_str(&String::from_utf8_lossy(bytes));
        true
    })
    .unwrap();
    let requests = server.requests();
    assert!(requests[0].ends_with(&body) && requests[1].ends_with(&body));
    assert!(
        Http.post(&server.url("/p"), &[], &format!("{body}\0"))
            .is_err()
    );
    assert!(nothing_stays("body"));
}

#[test]
fn stream_delivers_the_body_in_several_chunks_after_the_head() {
    let server = Server::start(vec![vec![
        Step::send(
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nx-id: 7\r\n\r\n",
            0,
        ),
        Step::send("data: 1\n\n", 300),
        Step::send("data: 2\n\n", 300),
    ]]);
    let mut seen: Vec<(u16, String)> = Vec::new();
    let head = Http
        .stream(&server.url("/s"), &[], "{}", &mut |head, bytes| {
            seen.push((head.status, String::from_utf8_lossy(bytes).into_owned()));
            true
        })
        .unwrap();
    assert!(seen.len() >= 2, "{seen:?}");
    assert!(seen.iter().all(|(status, _)| *status == 200));
    let all: String = seen.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(all, "data: 1\n\ndata: 2\n\n");
    assert!(head.headers.iter().any(|(n, v)| n == "x-id" && v == "7"));
}

#[test]
fn stream_stops_early_when_the_callback_says_so() {
    let server = Server::start(vec![vec![
        Step::send("HTTP/1.1 200 OK\r\n\r\n", 0),
        Step::send("first", 100),
        Step::send("second", 5000),
    ]]);
    let started = Instant::now();
    let mut calls = 0;
    let head = Http
        .stream(&server.url("/s"), &[], "", &mut |_, _| {
            calls += 1;
            false
        })
        .unwrap();
    assert_eq!((head.status, calls), (200, 1));
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn a_stream_within_a_time_limit_ends_quietly_with_what_arrived() {
    let server = Server::start(vec![vec![
        Step::send("HTTP/1.1 200 OK\r\n\r\n", 0),
        Step::send("data: 1\n\n", 100),
        Step::send("data: 2\n\n", 5000),
    ]]);
    let started = Instant::now();
    let mut seen = String::new();
    let head = Http
        .stream_within(&server.url("/s"), &[], "{}", 1, &mut |_, bytes| {
            seen.push_str(&String::from_utf8_lossy(bytes));
            true
        })
        .unwrap();
    assert_eq!((head.status, seen.as_str()), (200, "data: 1\n\n"));
    assert!(started.elapsed() < Duration::from_secs(4));
}

#[test]
fn a_post_within_a_time_limit_gives_up_when_the_server_is_slow() {
    let server = Server::start(vec![vec![Step::send("HTTP/1.1 200 OK\r\n\r\nlate", 5000)]]);
    let started = Instant::now();
    let error = Http
        .post_within(&server.url("/v1/traces"), &[], "{}", 1)
        .unwrap_err();
    assert!(error.contains("timed out"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(4));
}

#[test]
fn a_failed_request_never_echoes_headers_or_body() {
    let url = format!("http://127.0.0.1:{}/secret-path", closed_port());
    let headers = header("authorization", "Bearer TOPSECRET");
    for error in [
        Http.post(&url, &headers, "BODYSECRET").unwrap_err(),
        Http.get(&url, &headers).unwrap_err(),
        Http.stream(&url, &headers, "BODYSECRET", &mut |_, _| true)
            .unwrap_err(),
    ] {
        assert!(error.contains("could not connect"), "{error}");
        assert!(error.contains("(curl exit 7: "), "{error}");
        assert!(!error.contains("TOPSECRET") && !error.contains("BODYSECRET"));
        assert!(!error.contains("secret-path"));
    }
}

#[test]
fn urls_and_headers_with_line_breaks_or_other_schemes_are_refused() {
    assert!(Http.get("file:///etc/passwd", &[]).is_err());
    assert!(Http.get("http://127.0.0.1/\nurl = x", &[]).is_err());
    let injected = header("x", "a\r\nb: c");
    assert!(Http.get("http://127.0.0.1:1/", &injected).is_err());
    assert!(Http.post("http://127.0.0.1:1/", &[], "a\0b").is_err());
}

#[test]
fn a_body_that_starts_with_an_at_sign_is_sent_as_text_and_never_names_a_file_to_curl() {
    let folder = crate::testing::Folder::new("secret");
    let secret = format!("{}/id_rsa", folder.text());
    std::fs::write(&secret, "PRIVATE KEY").unwrap();
    let server = Server::start(vec![Server::reply(200, "ok"), Server::reply(200, "ok")]);
    let body = format!("@{secret}");
    assert_eq!(
        Http.post(&server.url("/p"), &[], &body).unwrap().status,
        200
    );
    assert_eq!(Http.put(&server.url("/p"), &[], &body).unwrap().status, 200);
    for seen in server.requests() {
        assert!(seen.ends_with(&body), "{seen:?}");
        assert!(!seen.contains("PRIVATE KEY"), "{seen:?}");
    }
}

#[test]
fn brackets_and_braces_in_an_address_reach_the_server_as_one_request() {
    let server = Server::start(vec![Server::reply(200, "one"), Server::reply(200, "two")]);
    let reply = Http
        .get(&server.url("/x?ids[]=1&range=[1-2]&pick={a,b}"), &[])
        .unwrap();
    assert_eq!((reply.status, reply.body.as_str()), (200, "one"));
    let seen = server.requests();
    assert_eq!(seen.len(), 1);
    assert!(
        seen[0].starts_with("GET /x?ids[]=1&range=[1-2]&pick={a,b} "),
        "{seen:?}"
    );
}
