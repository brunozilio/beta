use super::*;
use std::io::Cursor;
use std::io::Write;

fn lines(bytes: &[u8], largest: u64) -> Lines<Cursor<Vec<u8>>> {
    Lines {
        reader: BufReader::new(Cursor::new(bytes.to_vec())),
        largest,
    }
}

#[test]
fn lines_are_read_one_by_one_without_their_endings() {
    let read: Vec<String> = lines(b"{\"a\":1}\r\n{\"b\":2}\nlast", 64).collect();
    assert_eq!(read, ["{\"a\":1}", "{\"b\":2}", "last"]);
}

#[test]
fn a_line_over_the_limit_ends_the_reading_instead_of_filling_memory() {
    let mut sent = b"ok\n".to_vec();
    sent.extend(std::iter::repeat_n(b'x', 1000));
    sent.extend(b"\nafter\n");
    let read: Vec<String> = lines(&sent, 16).collect();
    assert_eq!(read, ["ok"]);
    let fits: Vec<String> = lines(b"0123456789abcdef\nnext\n", 17).collect();
    assert_eq!(fits, ["0123456789abcdef", "next"]);
}

#[test]
fn the_first_line_has_one_deadline_however_slowly_it_trickles() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let slow = thread::spawn(move || {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        for byte in b"{\"type\":\"ping\",\"key\":\"............\"" {
            if stream.write_all(&[*byte]).is_err() {
                return;
            }
            thread::sleep(Duration::from_millis(40));
        }
    });
    let (socket, _) = listener.accept().unwrap();
    let began = Instant::now();
    let hurried = Hurried {
        socket,
        deadline: Some(began + Duration::from_millis(300)),
    };
    let mut lines = Lines {
        reader: BufReader::new(hurried),
        largest: LARGEST_LINE,
    };
    assert_eq!(lines.next(), None);
    assert!(began.elapsed() < Duration::from_secs(2));
    drop(lines);
    slow.join().unwrap();
}
