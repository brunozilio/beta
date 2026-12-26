use local::timing::BEGINS;
use std::io::{self, Write};

pub(super) fn telling(script: &str) -> String {
    format!("printf '\\{BEGINS:03o}'; {script}")
}

pub(super) struct Beginning<'a, W> {
    output: W,
    marks: &'a dyn Fn(u8),
    heard: bool,
}

impl<'a, W: Write> Beginning<'a, W> {
    pub fn of(output: W, marks: &'a dyn Fn(u8)) -> Beginning<'a, W> {
        Beginning {
            output,
            marks,
            heard: false,
        }
    }
}

impl<W: Write> Write for Beginning<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.heard || bytes.is_empty() {
            return self.output.write(bytes);
        }
        self.heard = true;
        if bytes.first() != Some(&BEGINS) {
            return self.output.write(bytes);
        }
        (self.marks)(BEGINS);
        Ok(1)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.output.flush()
    }
}

#[cfg(test)]
mod tests;
