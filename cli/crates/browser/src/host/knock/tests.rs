use super::*;
use std::net::TcpListener;
use std::thread;

const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";

fn squatter(reply: &'static str) -> (u16, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let heard = thread::spawn(move || {
        let mut heard = Vec::new();
        listener.set_nonblocking(false).unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        let mut seen = Vec::new();
        let mut byte = [0u8; 1];
        while !seen.ends_with(b"}") && stream.read(&mut byte).unwrap_or(0) == 1 {
            seen.push(byte[0]);
        }
        heard.push(String::from_utf8_lossy(&seen).into_owned());
        let answer = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        );
        stream.write_all(answer.as_bytes()).unwrap();
        heard
    });
    (port, heard)
}

#[test]
fn whoever_only_holds_the_port_gets_a_nonce_and_never_the_key_or_the_request() {
    let forged = r#"{"proof":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=","nonce":"AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE="}"#;
    let (port, heard) = squatter(forged);
    let refused = asked(port, KEY, r#"{"op":"call","message":"private"}"#).unwrap_err();
    assert!(refused.contains("did not prove"), "{refused}");
    let heard = heard.join().unwrap();
    assert_eq!(heard.len(), 1);
    assert!(heard[0].contains(r#""op":"greet""#), "{}", heard[0]);
    assert!(!heard[0].contains(&base64::encode(KEY)));
    assert!(!heard[0].contains("private"));
    assert!(!heard[0].contains(PROOF_HEADER));
}

#[test]
fn an_answer_that_is_not_json_is_a_stranger_too() {
    let (port, heard) = squatter("hello");
    assert!(
        asked(port, KEY, "{}")
            .unwrap_err()
            .contains("did not prove")
    );
    heard.join().unwrap();
}
