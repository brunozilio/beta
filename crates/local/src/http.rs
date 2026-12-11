use crate::curl::{self, Call};
use crate::log::Exchange;
use sdk::ports::{self, Chunks, Head, Headers, Reply};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::time::{SystemTime, UNIX_EPOCH};

const MOST: usize = 32 * 1024 * 1024;
const INLINE: usize = 64 * 1024;

pub struct Http;

struct Spilled {
    path: String,
}

impl Spilled {
    fn new(kind: &str, bytes: &[u8]) -> Result<Spilled, String> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let name = format!(
            "{}-{kind}-{}-{stamp}",
            sys::brand::name(),
            std::process::id()
        );
        let path = std::env::temp_dir().join(name);
        let text = path.to_string_lossy().into_owned();
        let failed = |error: std::io::Error| {
            format!("could not keep the file to send: {error}; check the temporary folder")
        };
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(failed)?;
        let spilled = Spilled { path: text };
        file.write_all(bytes).map_err(failed)?;
        Ok(spilled)
    }
}

impl Drop for Spilled {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn carried(body: &str) -> Result<Option<Spilled>, String> {
    if body.len() <= INLINE {
        return Ok(None);
    }
    if body.contains('\0') {
        return Err("the request body has a NUL byte; send text only".to_string());
    }
    Spilled::new("body", body.as_bytes()).map(Some)
}

fn call<'a>(
    (method, url, headers): (&'static str, &'a str, &'a Headers),
    body: &'a str,
    spilled: &'a Option<Spilled>,
    seconds: Option<u64>,
) -> Call<'a> {
    let (body, upload) = match spilled {
        Some(spilled) => (None, Some(spilled.path.as_str())),
        None => (Some(body), None),
    };
    Call {
        method,
        url,
        headers,
        body,
        upload,
        seconds,
    }
}

fn sent(call: &Call) -> u64 {
    let body = call.body.map_or(0, str::len);
    let upload = call
        .upload
        .and_then(|path| std::fs::metadata(path).ok())
        .map_or(0, |found| found.len());
    u64::try_from(body).unwrap_or(0) + upload
}

fn logged(call: &Call, chunks: Chunks, closes_on_time: bool) -> Result<Head, String> {
    let mut exchange = Exchange::begin(call.method, call.url, call.headers, sent(call));
    let mut kept = |head: &Head, bytes: &[u8]| {
        exchange.keep(bytes);
        chunks(head, bytes)
    };
    let result = match closes_on_time {
        true => curl::window(call, &mut kept),
        false => curl::exchange(call, &mut kept),
    };
    exchange.end(&result);
    result
}

fn collect(call: &Call) -> Result<Reply, String> {
    let mut body = Vec::new();
    let mut crowded = false;
    let head = logged(
        call,
        &mut |_: &Head, bytes: &[u8]| {
            body.extend_from_slice(bytes);
            crowded = body.len() > MOST;
            !crowded
        },
        false,
    )?;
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
        let spilled = carried(body)?;
        collect(&call(("POST", url, headers), body, &spilled, None))
    }

    fn put(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        let spilled = carried(body)?;
        collect(&call(("PUT", url, headers), body, &spilled, None))
    }

    fn post_bytes(&self, url: &str, headers: &Headers, body: &[u8]) -> Result<Reply, String> {
        let spilled = Spilled::new("upload", body)?;
        collect(&Call {
            method: "POST",
            url,
            headers,
            body: None,
            upload: Some(&spilled.path),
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
        let spilled = carried(body)?;
        collect(&call(("POST", url, headers), body, &spilled, Some(seconds)))
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        collect(&Call {
            method: "GET",
            url,
            headers,
            body: None,
            upload: None,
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
        let spilled = carried(body)?;
        logged(
            &call(("POST", url, headers), body, &spilled, None),
            chunks,
            false,
        )
    }

    fn stream_within(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        seconds: u64,
        chunks: Chunks,
    ) -> Result<Head, String> {
        let spilled = carried(body)?;
        logged(
            &call(("POST", url, headers), body, &spilled, Some(seconds)),
            chunks,
            true,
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
    fn bytes_are_posted_whole_with_nul_and_invalid_text_and_leave_no_file_behind() {
        let server = Server::start(vec![Server::reply(200, "ok")]);
        let body = b"--b\r\nfile\0with\xffbytes\r\n--b--\r\n";
        let reply = Http.post_bytes(&server.url("/u"), &[], body).unwrap();
        assert_eq!(reply.status, 200);
        let seen = server.requests().remove(0);
        assert!(
            seen.ends_with("--b\r\nfile\0with\u{FFFD}bytes\r\n--b--\r\n"),
            "{seen:?}"
        );
        let mark = format!("{}-upload-{}-", sys::brand::name(), std::process::id());
        let left = std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().starts_with(&mark));
        assert!(!left);
    }

    #[test]
    fn a_body_too_long_for_one_curl_config_line_goes_through_a_file_left_behind_by_no_one() {
        let server = Server::start(vec![
            Server::reply(200, "ok"),
            vec![Step::send("HTTP/1.1 200 OK\r\n\r\ndata: 1\n\n", 0)],
        ]);
        let body = format!("{{\"text\": \"{}\"}}", "a\\n\"".repeat(100_000));
        let reply = Http.post(&server.url("/p"), &[], &body).unwrap();
        assert_eq!(reply.status, 200);
        let mut seen = String::new();
        Http.stream(&server.url("/s"), &[], &body, &mut |_, bytes| {
            seen.push_str(&String::from_utf8_lossy(bytes));
            true
        })
        .unwrap();
        let requests = server.requests();
        assert!(requests[0].ends_with(&body) && requests[1].ends_with(&body));
        assert!(
            Http.post(&server.url("/p"), &[], &format!("{body}\0"))
                .is_err()
        );
        let mark = format!("{}-body-{}-", sys::brand::name(), std::process::id());
        let left = std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().starts_with(&mark));
        assert!(!left);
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
    fn a_stream_within_a_time_limit_ends_quietly_with_what_arrived() {
        let server = Server::start(vec![vec![
            Step::send("HTTP/1.1 200 OK\r\n\r\n", 0),
            Step::send("data: 1\n\n", 100),
            Step::send("data: 2\n\n", 5000),
        ]]);
        let started = Instant::now();
        let mut seen = String::new();
        let head = Http
            .stream_within(&server.url("/s"), &[], "{}", 1, &mut |_, bytes| {
                seen.push_str(&String::from_utf8_lossy(bytes));
                true
            })
            .unwrap();
        assert_eq!((head.status, seen.as_str()), (200, "data: 1\n\n"));
        assert!(started.elapsed() < Duration::from_secs(4));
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
            assert!(error.contains("(curl exit 7: "), "{error}");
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
