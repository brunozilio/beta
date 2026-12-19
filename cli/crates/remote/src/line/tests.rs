use super::{prompt, send};
use std::io::{self, Write};
use std::net::{TcpListener, TcpStream};

#[derive(Default)]
struct Writes(Vec<Vec<u8>>);

impl Write for Writes {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.push(bytes.to_vec());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_line_leaves_in_one_write_with_its_end() {
    let mut writes = Writes::default();
    send(&mut writes, "{\"type\":\"keys\"}").unwrap();
    assert_eq!(writes.0, [b"{\"type\":\"keys\"}\n".to_vec()]);
}

#[test]
fn a_prompt_socket_never_holds_a_small_message_back() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    prompt(&socket);
    assert!(socket.nodelay().unwrap());
}
