use super::front::{Printer, text};
use sdk::ports::Browser;
use std::io::Write;

pub struct Linked<'a, W: Write + Send>(pub &'a Printer<W>);

impl<W: Write + Send> Browser for Linked<'_, W> {
    fn open(&self, url: &str, code: Option<&str>) -> Result<(), String> {
        let fields = vec![("url", text(url)), ("code", text(code.unwrap_or_default()))];
        self.0.event("link", fields)
    }
}

#[cfg(test)]
mod tests;
