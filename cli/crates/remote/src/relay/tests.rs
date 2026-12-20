use super::{Relay, refused};
use crate::files::{Ports, write_ports};
use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

#[test]
fn the_relay_signs_in_by_itself_and_lends_its_own_environment() {
    let home = std::env::temp_dir().join(format!("relay-{}", std::process::id()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let agent = listener.local_addr().unwrap().port();
    write_ports(&home, Ports { phone: 0, agent }).unwrap();
    let daemon = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket.write_all(b"{\"type\":\"sessions\"}\n").unwrap();
        let lines = BufReader::new(socket).lines();
        lines.map_while(Result::ok).collect::<Vec<_>>()
    });
    let trusted = Arc::new(AtomicBool::new(false));
    let told = Arc::clone(&trusted);
    let relay = Relay {
        home: &home,
        root: "/w",
        trusted: false,
        environment: vec![("TOKEN".into(), "there".into())],
        trust: Box::new(move || {
            told.store(true, Ordering::SeqCst);
            Ok(())
        }),
    };
    let input = "{\"type\":\"trust\"}\n{\"type\":\"start\",\"environment\":{\"TOKEN\":\"here\"}}\n{\"type\":\"keys\",\"data\":\"a\"}\n";
    let mut output = Vec::new();
    relay.run(Cursor::new(input), &mut output).unwrap();
    let heard = daemon.join().unwrap();
    let _ = std::fs::remove_dir_all(&home);
    assert!(heard[0].contains("\"view\""));
    assert!(heard[1].contains("\"there\""));
    assert!(!heard[1].contains("\"here\""));
    assert_eq!(heard[2], "{\"type\":\"keys\",\"data\":\"a\"}");
    assert_eq!(heard.len(), 3);
    assert!(trusted.load(Ordering::SeqCst));
    let output = String::from_utf8(output).unwrap();
    assert!(output.starts_with("{\"type\":\"linked\",\"root\":\"/w\",\"trusted\":false}\n"));
    assert!(!output.contains("key"));
}

#[test]
fn a_refusal_is_one_line_the_other_side_reads() {
    let mut output = Vec::new();
    refused(&mut output, "no such folder").unwrap();
    assert_eq!(
        String::from_utf8(output).unwrap(),
        "{\"type\":\"error\",\"text\":\"no such folder\"}\n"
    );
}
