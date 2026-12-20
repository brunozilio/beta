use std::io;
use std::net::{Shutdown, TcpStream};

use crate::line;

pub(super) trait Route: Send {
    fn send(&self, text: &str) -> io::Result<()>;
    fn close(&self);
}

impl Route for TcpStream {
    fn send(&self, text: &str) -> io::Result<()> {
        line::send(self, text)
    }

    fn close(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}
