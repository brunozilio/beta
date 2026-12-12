use super::{Level, enabled, redact, write};
use sdk::ports::{Head, Headers};
use std::time::Instant;

const KEPT: usize = 4 * 1024;

pub struct Exchange<'a> {
    method: &'a str,
    url: &'a str,
    headers: &'a Headers,
    sent: u64,
    began: Instant,
    body: Vec<u8>,
    received: usize,
    keeping: bool,
}

impl<'a> Exchange<'a> {
    pub fn begin(method: &'a str, url: &'a str, headers: &'a Headers, sent: u64) -> Self {
        Exchange {
            method,
            url,
            headers,
            sent,
            began: Instant::now(),
            body: Vec::new(),
            received: 0,
            keeping: enabled(Level::Error),
        }
    }

    pub fn keep(&mut self, bytes: &[u8]) {
        if !self.keeping {
            return;
        }
        self.received += bytes.len();
        let room = KEPT.saturating_sub(self.body.len());
        self.body.extend_from_slice(&bytes[..bytes.len().min(room)]);
    }

    pub fn end(self, result: &Result<Head, String>) {
        let level = match result {
            Ok(head) if head.status < 400 => Level::Info,
            _ => Level::Error,
        };
        if enabled(level) {
            write(level, &self.lines(result, enabled(Level::Debug)));
        }
    }

    fn lines(&self, result: &Result<Head, String>, detailed: bool) -> Vec<String> {
        let took = self.began.elapsed().as_millis();
        let address = redact::url(self.url);
        let mut lines = vec![match result {
            Ok(head) => format!("{} {address} -> {} in {took} ms", self.method, head.status),
            Err(error) => format!("{} {address} failed in {took} ms: {error}", self.method),
        }];
        if detailed {
            lines.extend(
                self.headers
                    .iter()
                    .map(|(name, value)| format!("> {name}: {}", redact::header(name, value))),
            );
            lines.push(format!("> body: {} bytes", self.sent));
            if let Ok(head) = result {
                lines.extend(
                    head.headers
                        .iter()
                        .map(|(name, value)| format!("< {name}: {}", redact::header(name, value))),
                );
            }
        }
        let failed = !matches!(result, Ok(head) if head.status < 400);
        if detailed || failed {
            lines.extend(self.shown());
        }
        lines
    }

    fn shown(&self) -> Vec<String> {
        if self.received == 0 {
            return Vec::new();
        }
        let text = redact::body(&self.body);
        let mut lines: Vec<String> = text.lines().map(|line| format!("< {line}")).collect();
        if self.received > self.body.len() {
            lines.push(format!(
                "< ... {} of {} bytes shown",
                self.body.len(),
                self.received
            ));
        }
        lines
    }
}

#[cfg(test)]
mod tests;
