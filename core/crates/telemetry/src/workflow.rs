mod metrics;
mod otlp;
mod spans;

pub use crate::Telemetry;

use json::Value;
use sdk::workflow::ports::Http;
use sdk::workflow::{Span, Tracer};
use std::sync::{Mutex, MutexGuard, PoisonError};

const TRACES: &str = "/v1/traces";
const METRICS: &str = "/v1/metrics";
const SECONDS: u64 = 10;
const BATCH: usize = 512;
const KEPT: usize = 8_192;

#[derive(Default)]
struct Kept {
    spans: Vec<Span>,
    dropped: usize,
}

pub struct Exporter<'a> {
    telemetry: Telemetry,
    http: &'a dyn Http,
    kept: Mutex<Kept>,
}

impl<'a> Exporter<'a> {
    pub fn new(telemetry: Telemetry, http: &'a dyn Http) -> Self {
        Exporter {
            telemetry,
            http,
            kept: Mutex::new(Kept::default()),
        }
    }

    fn held(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn post(&self, path: &str, body: &Value) -> Result<(), String> {
        let mut headers = vec![("content-type".to_string(), "application/json".to_string())];
        headers.extend(self.telemetry.headers.iter().cloned());
        let url = format!("{}{path}", self.telemetry.endpoint);
        let reply = self
            .http
            .post_within(&url, &headers, &body.to_json(), SECONDS);
        let reply = reply.map_err(|error| {
            format!(
                "Telemetry was not sent: {}; check the collector and the telemetry setting",
                self.hidden(error)
            )
        })?;
        if !(200..300).contains(&reply.status) {
            return Err(format!(
                "Telemetry was not sent: the collector answered {} to {path}; check the collector and the telemetry setting",
                reply.status
            ));
        }
        Ok(())
    }

    fn hidden(&self, mut error: String) -> String {
        for (_, value) in &self.telemetry.headers {
            if !value.is_empty() {
                error = error.replace(value.as_str(), "[hidden]");
            }
        }
        error
    }

    fn sent(&self, spans: &[Span]) -> Result<(), String> {
        let resource = &self.telemetry.attributes;
        for batch in spans.chunks(BATCH) {
            self.post(TRACES, &spans::encode(batch, resource))?;
        }
        match metrics::encode(spans, resource) {
            Some(body) => self.post(METRICS, &body),
            None => Ok(()),
        }
    }
}

impl Tracer for Exporter<'_> {
    fn record(&self, span: Span) {
        let mut kept = self.held();
        if kept.spans.len() < KEPT {
            kept.spans.push(span);
        } else {
            kept.dropped += 1;
        }
    }

    fn export(&self) -> Result<(), String> {
        let Kept { spans, dropped } = std::mem::take(&mut *self.held());
        self.sent(&spans)?;
        if dropped > 0 {
            return Err(format!(
                "Telemetry left out {dropped} spans past the {KEPT} kept between two exports; export more often"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
