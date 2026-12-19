use super::answers;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

fn serving(status: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let _ = socket.read(&mut [0; 1024]);
        write!(socket, "HTTP/1.1 {status}\r\n\r\n").unwrap();
    });
    address
}

#[test]
fn a_page_answers_unless_it_fails_or_nothing_listens() {
    assert!(answers(&serving("200 OK")));
    assert!(answers(&serving("404 Not Found")));
    assert!(!answers(&serving("500 Internal Server Error")));
    let gone = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    assert!(!answers(&format!("http://{gone}")));
}

#[test]
fn only_this_computer_is_asked() {
    assert!(!answers("http://192.0.2.1:80"));
    assert!(!answers("https://127.0.0.1:1"));
}
