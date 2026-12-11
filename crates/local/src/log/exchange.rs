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
mod tests {
    use super::*;

    fn exchange<'a>(headers: &'a Headers, body: &[u8]) -> Exchange<'a> {
        let mut exchange = Exchange::begin(
            "POST",
            "https://www.figma.com/api/session/app_auth",
            headers,
            22,
        );
        exchange.keeping = true;
        exchange.keep(body);
        exchange
    }

    fn head(status: u16) -> Head {
        Head {
            status,
            headers: vec![(
                "set-cookie".to_string(),
                "figma.session=BAh7; path=/".to_string(),
            )],
        }
    }

    #[test]
    fn an_answered_exchange_is_one_line_with_its_status_and_time() {
        let headers = vec![("Cookie".to_string(), String::new())];
        let lines = exchange(&headers, br#"{"meta":{"id":"abc"}}"#).lines(&Ok(head(200)), false);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].starts_with("POST https://www.figma.com/api/session/app_auth -> 200 in "));
    }

    #[test]
    fn a_detailed_exchange_shows_headers_and_body_without_their_secrets() {
        let headers = vec![
            ("Accept".to_string(), "application/json".to_string()),
            ("Authorization".to_string(), "Bearer t".to_string()),
        ];
        let answer = br#"{"meta":{"id":"abc"},"access_token":"t1"}"#;
        let lines = exchange(&headers, answer).lines(&Ok(head(200)), true);
        assert_eq!(
            lines[1..],
            [
                "> Accept: application/json",
                "> Authorization: [hidden]",
                "> body: 22 bytes",
                "< set-cookie: figma.session=[hidden]; path=/",
                r#"< {"meta":{"id":"abc"},"access_token":"[hidden]"}"#,
            ]
        );
    }

    #[test]
    fn a_refused_or_failed_exchange_shows_what_came_back_without_the_headers() {
        let headers = vec![("Authorization".to_string(), "Bearer t".to_string())];
        let lines = exchange(&headers, b"<html>blocked</html>").lines(&Ok(head(403)), false);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].contains("-> 403 in "));
        assert_eq!(lines[1], "< <html>blocked</html>");
        let failed = exchange(&headers, b"").lines(&Err("could not connect".to_string()), false);
        assert_eq!(failed.len(), 1);
        assert!(failed[0].ends_with("ms: could not connect"));
    }

    #[test]
    fn a_long_body_keeps_its_start_and_says_how_much_came() {
        let headers = Vec::new();
        let long = vec![b'a'; KEPT + 10];
        let lines = exchange(&headers, &long).lines(&Ok(head(500)), false);
        assert_eq!(
            lines.last().unwrap(),
            &format!("< ... {KEPT} of {} bytes shown", KEPT + 10)
        );
    }
}
