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
mod tests {
    use super::{Exporter, Telemetry};
    use sdk::{Span, Tracer, Work};
    use testkit::ScriptedHttp;

    fn telemetry() -> Telemetry {
        Telemetry {
            endpoint: "http://localhost:4318".to_string(),
            headers: vec![("dd-api-key".to_string(), "s3cret".to_string())],
            attributes: vec![("team".to_string(), "payments".to_string())],
            content: false,
        }
    }

    fn tool() -> Span {
        Span {
            trace: "0af7651916cd43dd8448eb211c80319c".to_string(),
            id: "00f067aa0ba902b7".to_string(),
            parent: String::new(),
            conversation: "0001-abc".to_string(),
            task: None,
            work: Work::Tool {
                name: "Read".to_string(),
                call: "toolu_1".to_string(),
            },
            content: None,
            start_ms: 1,
            end_ms: 2,
            error: None,
        }
    }

    #[test]
    fn spans_are_kept_until_the_export_posts_them_once_as_json() {
        let http = ScriptedHttp::default();
        http.says(200, "{}", &[]);
        let exporter = Exporter::new(telemetry(), &http);
        exporter.record(tool());
        exporter.record(tool());
        assert!(http.calls.lock().unwrap().is_empty());
        assert_eq!(exporter.export(), Ok(()));
        assert_eq!(exporter.export(), Ok(()));
        let calls = http.calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 1);
        let (url, headers, body) = &calls[0];
        assert_eq!(url, "http://localhost:4318/v1/traces");
        assert!(headers.contains(&("content-type".to_string(), "application/json".to_string())));
        assert!(headers.contains(&("dd-api-key".to_string(), "s3cret".to_string())));
        assert_eq!(body.matches("execute_tool Read").count(), 2);
        assert!(body.contains("payments"));
    }

    #[test]
    fn a_failed_export_says_so_and_drops_the_spans_it_could_not_send() {
        let http = ScriptedHttp::default();
        http.says(503, "busy", &[]);
        let exporter = Exporter::new(telemetry(), &http);
        exporter.record(tool());
        assert!(exporter.export().unwrap_err().contains("answered 503"));
        exporter.record(tool());
        let unreachable = exporter.export().unwrap_err();
        assert!(
            unreachable.starts_with("Telemetry was not sent"),
            "{unreachable}"
        );
        assert!(!unreachable.contains("s3cret"));
        assert_eq!(http.calls.lock().unwrap().len(), 2);
    }
}
