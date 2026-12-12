mod config;
mod content;
mod otlp;

pub use config::{Telemetry, settings};

use sdk::ports::Http;
use sdk::{Span, Tracer};
use std::sync::{Mutex, PoisonError};

const TRACES: &str = "/v1/traces";
const SECONDS: u64 = 2;
const WITH_CONTENT: u64 = 10;

pub struct Exporter<'a> {
    telemetry: Telemetry,
    http: &'a dyn Http,
    spans: Mutex<Vec<Span>>,
}

impl<'a> Exporter<'a> {
    pub fn new(telemetry: Telemetry, http: &'a dyn Http) -> Self {
        Exporter {
            telemetry,
            http,
            spans: Mutex::new(Vec::new()),
        }
    }

    fn taken(&self) -> Vec<Span> {
        let mut spans = self.spans.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *spans)
    }
}

impl Tracer for Exporter<'_> {
    fn record(&self, span: Span) {
        let mut spans = self.spans.lock().unwrap_or_else(PoisonError::into_inner);
        spans.push(span);
    }

    fn content(&self) -> bool {
        self.telemetry.content
    }

    fn export(&self) -> Result<(), String> {
        let spans = self.taken();
        if spans.is_empty() {
            return Ok(());
        }
        let body = otlp::encode(&spans, &self.telemetry.attributes).to_json();
        let mut headers = vec![("content-type".to_string(), "application/json".to_string())];
        headers.extend(self.telemetry.headers.iter().cloned());
        let url = format!("{}{TRACES}", self.telemetry.endpoint);
        let seconds = match self.telemetry.content {
            true => WITH_CONTENT,
            false => SECONDS,
        };
        let reply = self.http.post_within(&url, &headers, &body, seconds);
        let reply = reply.map_err(|error| format!("Telemetry was not sent: {error}"))?;
        if !(200..300).contains(&reply.status) {
            return Err(format!(
                "Telemetry was not sent: {url} answered {}; check the collector and the telemetry setting",
                reply.status
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
