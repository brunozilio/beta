use super::SCHEME;
use json::Value;
use sdk::ports::{Chunks, Head, Headers, Http, Reply};
use std::time::Duration;

pub struct Offline<'a> {
    pub real: &'a dyn Http,
    pub pace: Duration,
}

impl Http for Offline<'_> {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        if !url.starts_with(SCHEME) {
            return self.real.post(url, headers, body);
        }
        Ok(Reply {
            status: 200,
            body: "{}".to_string(),
        })
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        if !url.starts_with(SCHEME) {
            return self.real.get(url, headers);
        }
        self.post(url, headers, "")
    }

    fn stream(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        if !url.starts_with(SCHEME) {
            return self.real.stream(url, headers, body, chunks);
        }
        let head = Head {
            status: 200,
            headers: Vec::new(),
        };
        let body = json::parse(body)?;
        for line in body
            .get("lines")
            .and_then(Value::as_array)
            .unwrap_or_default()
        {
            std::thread::sleep(self.pace);
            if !chunks(&head, format!("{}\n", line.to_json()).as_bytes()) {
                break;
            }
        }
        Ok(head)
    }
}
