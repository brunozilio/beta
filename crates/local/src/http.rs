use crate::curl::{self, Call};
use sdk::ports::{self, Chunks, Head, Headers, Reply};

const MOST: usize = 32 * 1024 * 1024;

pub struct Http;

fn collect(call: &Call) -> Result<Reply, String> {
    let mut body = Vec::new();
    let mut crowded = false;
    let head = curl::exchange(call, &mut |_: &Head, bytes: &[u8]| {
        body.extend_from_slice(bytes);
        crowded = body.len() > MOST;
        !crowded
    })?;
    if crowded {
        return Err("the response is too large; ask for less data".to_string());
    }
    Ok(Reply {
        status: head.status,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

impl ports::Http for Http {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        collect(&Call {
            method: "POST",
            url,
            headers,
            body: Some(body),
            seconds: None,
        })
    }

    fn put(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        collect(&Call {
            method: "PUT",
            url,
            headers,
            body: Some(body),
            seconds: None,
        })
    }

    fn post_within(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        seconds: u64,
    ) -> Result<Reply, String> {
        collect(&Call {
            method: "POST",
            url,
            headers,
            body: Some(body),
            seconds: Some(seconds),
        })
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        collect(&Call {
            method: "GET",
            url,
            headers,
            body: None,
            seconds: None,
        })
    }

    fn stream(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        curl::exchange(
            &Call {
                method: "POST",
                url,
                headers,
                body: Some(body),
                seconds: None,
            },
            chunks,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Server, Step, closed_port};
    use ports::Http as _;
    use std::time::{Duration, Instant};

    fn header(name: &str, value: &str) -> Vec<(String, String)> {
        vec![(name.to_string(), value.to_string())]
    }

    #[test]
    fn get_returns_the_status_the_body_and_sends_the_headers() {
        let server = Server::start(vec![Server::reply(404, "nothing here")]);
        let reply = Http
            .get(&server.url("/x?a=1"), &header("x-token", "abc"))
            .unwrap();
        assert_eq!((reply.status, reply.body.as_str()), (404, "nothing here"));
        let seen = server.requests().remove(0).to_lowercase();
        assert!(seen.starts_with("get /x?a=1 "));
        assert!(seen.contains("x-token: abc"));
    }

    #[test]
    fn post_sends_the_body_untouched_even_with_quotes_newlines_and_backslashes() {
        let server = Server::start(vec![Server::reply(200, "ok")]);
        let body = "{\"a\": \"line\\n\nnext\ttab \\\" \"}";
        let reply = Http.post(&server.url("/p"), &[], body).unwrap();
        assert_eq!(reply.status, 200);
        assert!(server.requests().remove(0).ends_with(body));
    }

    #[test]
    fn stream_delivers_the_body_in_several_chunks_after_the_head() {
        let server = Server::start(vec![vec![
            Step::send(
                "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nx-id: 7\r\n\r\n",
                0,
            ),
            Step::send("data: 1\n\n", 300),
            Step::send("data: 2\n\n", 300),
        ]]);
        let mut seen: Vec<(u16, String)> = Vec::new();
        let head = Http
            .stream(&server.url("/s"), &[], "{}", &mut |head, bytes| {
                seen.push((head.status, String::from_utf8_lossy(bytes).into_owned()));
                true
            })
            .unwrap();
        assert!(seen.len() >= 2, "{seen:?}");
        assert!(seen.iter().all(|(status, _)| *status == 200));
        let all: String = seen.iter().map(|(_, text)| text.as_str()).collect();
        assert_eq!(all, "data: 1\n\ndata: 2\n\n");
        assert!(head.headers.iter().any(|(n, v)| n == "x-id" && v == "7"));
    }

    #[test]
    fn stream_stops_early_when_the_callback_says_so() {
        let server = Server::start(vec![vec![
            Step::send("HTTP/1.1 200 OK\r\n\r\n", 0),
            Step::send("first", 100),
            Step::send("second", 5000),
        ]]);
        let started = Instant::now();
        let mut calls = 0;
        let head = Http
            .stream(&server.url("/s"), &[], "", &mut |_, _| {
                calls += 1;
                false
            })
            .unwrap();
        assert_eq!((head.status, calls), (200, 1));
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn a_post_within_a_time_limit_gives_up_when_the_server_is_slow() {
        let server = Server::start(vec![vec![Step::send("HTTP/1.1 200 OK\r\n\r\nlate", 5000)]]);
        let started = Instant::now();
        let error = Http
            .post_within(&server.url("/v1/traces"), &[], "{}", 1)
            .unwrap_err();
        assert!(error.contains("timed out"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn a_failed_request_never_echoes_headers_or_body() {
        let url = format!("http://127.0.0.1:{}/secret-path", closed_port());
        let headers = header("authorization", "Bearer TOPSECRET");
        for error in [
            Http.post(&url, &headers, "BODYSECRET").unwrap_err(),
            Http.get(&url, &headers).unwrap_err(),
            Http.stream(&url, &headers, "BODYSECRET", &mut |_, _| true)
                .unwrap_err(),
        ] {
            assert!(error.contains("could not connect"), "{error}");
            assert!(!error.contains("TOPSECRET") && !error.contains("BODYSECRET"));
            assert!(!error.contains("secret-path"));
        }
    }

    #[test]
    fn urls_and_headers_with_line_breaks_or_other_schemes_are_refused() {
        assert!(Http.get("file:///etc/passwd", &[]).is_err());
        assert!(Http.get("http://127.0.0.1/\nurl = x", &[]).is_err());
        let injected = header("x", "a\r\nb: c");
        assert!(Http.get("http://127.0.0.1:1/", &injected).is_err());
        assert!(Http.post("http://127.0.0.1:1/", &[], "a\0b").is_err());
    }
}
