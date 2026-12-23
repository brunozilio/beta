use super::super::{Cloud, ENDED};
use super::{Linked, connect};
use access::{Admitted, Identity, Principal, Role};
use remote::{Seat, Seen};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;
use web::{Door, Reached, Site, Terminals};

struct Nobody;

impl Identity for Nobody {
    fn identify(&self, _: &str) -> Option<Principal> {
        None
    }

    fn mark(&self, _: &str) -> Option<String> {
        None
    }

    fn marked(&self, _: &str) -> Option<Principal> {
        None
    }
}

fn daemon() -> (std::net::SocketAddr, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (heard, lines) = channel();
    thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        for line in BufReader::new(socket.try_clone().unwrap()).lines() {
            let Ok(line) = line else {
                return;
            };
            let _ = heard.send(line);
            let screen = "{\"type\":\"screen\",\"session\":\"s1\",\"data\":\"ol\u{e1}\"}\n";
            let _ = socket.write_all(screen.as_bytes());
        }
        let _ = heard.send("gone".to_string());
    });
    (address, lines)
}

fn site(door: Door, daemon: std::net::SocketAddr) -> httpd::Server {
    let reach = move |_: &Principal| {
        Ok(Reached {
            root: "/work".to_string(),
            socket: TcpStream::connect(daemon).map_err(|e| e.to_string())?,
        })
    };
    web::serve(Site {
        documents: None,
        calls: web::Calls::default(),
        people: None,
        browsers: None,
        address: "127.0.0.1:0".to_string(),
        url: None,
        door,
        private: false,
        sign_on: None,
        provisioned: None,
        noted: Box::new(|_, _| {}),
        board: None,
        terminals: Some(Terminals::new(Arc::new(reach))),
    })
    .unwrap()
}

#[test]
fn what_waits_goes_in_posts_of_a_bounded_size_and_in_order() {
    let (lines, typed) = channel();
    for letter in ["b", "c", "d"] {
        lines.send(letter.repeat(100 * 1024)).unwrap();
    }
    let first = super::batched("a".repeat(100 * 1024), &typed);
    assert_eq!(first.len(), 300 * 1024);
    assert!(first.starts_with('a') && first.ends_with('c'));
    let second = super::batched(typed.recv().unwrap(), &typed);
    assert_eq!(second, "d".repeat(100 * 1024));
}

#[test]
fn a_terminal_types_and_sees_through_the_web_until_its_access_ends() {
    let door = Door::new(Arc::new(Nobody));
    let token = door
        .admit(Admitted {
            principal: Principal {
                id: "ana".to_string(),
                name: "ana".to_string(),
                role: Role::Operator,
            },
            lasts: Duration::from_secs(60),
        })
        .unwrap();
    let (daemon, lines) = daemon();
    let server = site(door.clone(), daemon);
    let cloud = Cloud {
        address: format!("http://127.0.0.1:{}", server.port),
        token: token.clone(),
    };
    let Linked {
        mut viewer, root, ..
    } = connect(&cloud, "").unwrap();
    assert_eq!(root, "/work");
    viewer.open("s1", (80, 24), &Seat::default()).unwrap();
    for key in ["a", "b", "c"] {
        viewer.keys(key).unwrap();
    }
    let wait = Duration::from_secs(10);
    let typed: Vec<String> = (0..4).map(|_| lines.recv_timeout(wait).unwrap()).collect();
    assert!(typed[0].contains("\"open\""));
    for (line, key) in typed[1..].iter().zip(["a", "b", "c"]) {
        assert!(line.contains(&format!("\"data\":\"{key}\"")), "{line}");
    }
    assert_eq!(viewer.next(wait), Seen::Screen("ol\u{e1}".to_string()));
    door.leave(&token);
    assert_eq!(lines.recv_timeout(Duration::from_secs(20)).unwrap(), "gone");
    assert_eq!(connect(&cloud, "").err().unwrap(), ENDED);
    server.stop();
}
