use std::io::Write;
use std::net::TcpStream;

pub(super) fn escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&#39;".to_string(),
            other if other.is_control() => " ".to_string(),
            other => other.to_string(),
        })
        .collect()
}

pub(super) fn respond(stream: &mut TcpStream, status: &str, extra: &str, text: &str) {
    let body = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>Sign-in</title><p>{}</p>",
        escape(text)
    );
    let reply = format!(
        "HTTP/1.1 {status}\r\n{extra}content-type: text/html; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-store\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(reply.as_bytes());
    let _ = stream.flush();
}

pub(super) fn send(stream: &mut TcpStream, status: &str, extra: &str, kind: &str, body: &str) {
    let reply = format!(
        "HTTP/1.1 {status}\r\n{extra}content-type: {kind}\r\ncontent-length: {}\r\ncache-control: no-store\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(reply.as_bytes());
    let _ = stream.flush();
}
