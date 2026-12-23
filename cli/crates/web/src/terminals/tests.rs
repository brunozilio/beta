use super::{Reached, Terminals};
use access::{Principal, Role};
use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

fn person(name: &str) -> Principal {
    Principal {
        id: name.to_string(),
        name: name.to_string(),
        role: Role::Operator,
    }
}

fn terminals() -> (Terminals, TcpListener) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let terminals = Terminals::new(Arc::new(move |_: &Principal| {
        Ok(Reached {
            root: "/work".to_string(),
            socket: TcpStream::connect(address).unwrap(),
        })
    }));
    (terminals, listener)
}

#[test]
fn a_terminal_nobody_reads_does_not_hold_the_others() {
    let (terminals, listener) = terminals();
    let (stuck, _first) = terminals.opened(&person("ana")).unwrap();
    let (_unread, _) = listener.accept().unwrap();
    let (free, _second) = terminals.opened(&person("bia")).unwrap();
    let (_other, _) = listener.accept().unwrap();
    let held = terminals.clone();
    let slow = std::thread::spawn(move || {
        let body = vec![b'x'; 64 * 1024 * 1024];
        held.typed(&person("ana"), &format!("link={stuck}&turn=1"), &body)
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    let started = std::time::Instant::now();
    let typed = terminals.typed(&person("bia"), &format!("link={free}&turn=1"), b"a\n");
    assert_eq!(typed, Ok(()));
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    assert!(slow.join().unwrap().is_err());
}

#[test]
fn keys_arrive_in_order_once_and_only_from_their_own_person() {
    let (terminals, listener) = terminals();
    let (link, _reached) = terminals.opened(&person("ana")).unwrap();
    let (daemon, _) = listener.accept().unwrap();
    let typed = |who: &str, turn: u64, body: &str| {
        terminals.typed(
            &person(who),
            &format!("link={link}&turn={turn}"),
            body.as_bytes(),
        )
    };
    assert_eq!(typed("ana", 1, "a\n"), Ok(()));
    assert_eq!(typed("ana", 1, "a\n"), Ok(()));
    assert!(typed("bia", 2, "evil\n").is_err());
    assert!(typed("ana", 3, "late\n").is_err());
    assert_eq!(typed("ana", 2, "b\n"), Ok(()));
    terminals.follows(&person("bia"), &format!("after={link}"));
    assert_eq!(typed("ana", 2, ""), Ok(()));
    terminals.follows(&person("ana"), &format!("after={link}"));
    assert!(typed("ana", 3, "c\n").is_err());
    let heard: Vec<String> = BufReader::new(daemon)
        .lines()
        .map_while(Result::ok)
        .collect();
    assert_eq!(heard, ["a", "b"]);
}
