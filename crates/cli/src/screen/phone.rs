use std::io::{self, Write};

pub struct PhoneOut {
    link: remote::Link,
    phone: u64,
    buffer: Vec<u8>,
}

impl PhoneOut {
    pub fn new(link: remote::Link, phone: u64) -> PhoneOut {
        PhoneOut {
            link,
            phone,
            buffer: Vec::new(),
        }
    }
}

impl Write for PhoneOut {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.buffer.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if !self.buffer.is_empty() {
            let frame = String::from_utf8_lossy(&self.buffer).into_owned();
            self.buffer.clear();
            self.link.screen(self.phone, &frame);
        }
        Ok(())
    }
}
