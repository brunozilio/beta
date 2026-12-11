use sdk::ports::{Chunks, Head, Headers};
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};

const CONNECT_SECONDS: u32 = 30;
const STALL_SECONDS: u32 = 120;
const BUFFER: usize = 16 * 1024;
const SEPARATOR: &[u8] = b"\r\n\r\n";
const TIMED_OUT: i32 = 28;
const SAID_MOST: usize = 300;

pub struct Call<'a> {
    pub method: &'a str,
    pub url: &'a str,
    pub headers: &'a Headers,
    pub body: Option<&'a str>,
    pub upload: Option<&'a str>,
    pub seconds: Option<u64>,
}

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn plain(label: &str, text: &str) -> Result<(), String> {
    if text.chars().any(char::is_control) {
        return Err(format!(
            "the {label} has a control character; remove line breaks and NUL from it"
        ));
    }
    Ok(())
}

fn address(url: &str) -> Result<(), String> {
    plain("URL", url)?;
    if url.starts_with("http://") || url.starts_with("https://") {
        Ok(())
    } else {
        Err("only http:// and https:// addresses can be requested; check the URL".to_string())
    }
}

fn setup(url: &str, headers: &Headers) -> Result<String, String> {
    address(url)?;
    let mut config = format!(
        "silent\nshow-error\nurl = {}\nproto = \"=http,https\"\nconnect-timeout = {CONNECT_SECONDS}\nspeed-limit = 1\nspeed-time = {STALL_SECONDS}\n",
        quote(url)
    );
    for (name, value) in headers {
        plain("header name", name)?;
        plain("header value", value)?;
        if name.is_empty() || name.contains(':') {
            return Err("a header name is empty or has a colon; fix the header list".to_string());
        }
        config.push_str(&format!(
            "header = {}\n",
            quote(&format!("{name}: {value}"))
        ));
    }
    Ok(config)
}

fn exchange_config(call: &Call) -> Result<String, String> {
    let mut config = setup(call.url, call.headers)?;
    config.push_str("include\nsuppress-connect-headers\nno-buffer\n");
    if let Some(seconds) = call.seconds {
        config.push_str(&format!("max-time = {seconds}\n"));
    }
    config.push_str(&format!("request = {}\n", quote(call.method)));
    if let Some(body) = call.body {
        if body.contains('\0') {
            return Err("the request body has a NUL byte; send text only".to_string());
        }
        config.push_str(&format!("data-binary = {}\n", quote(body)));
    }
    if let Some(path) = call.upload {
        plain("upload path", path)?;
        config.push_str(&format!("data-binary = {}\n", quote(&format!("@{path}"))));
    }
    Ok(config)
}

fn spawn(config: &str) -> Result<Child, String> {
    let mut child = Command::new("curl")
        .args(["-q", "-K", "-"])
        .envs(crate::no_proxy::rewritten())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("could not start curl: {error}; install curl and try again"))?;
    let sent = child
        .stdin
        .take()
        .map(|mut stdin| stdin.write_all(config.as_bytes()));
    if !matches!(sent, Some(Ok(()))) {
        let _ = child.kill();
        return Err("could not send the request to curl; try again".to_string());
    }
    Ok(child)
}

fn reason(code: i32) -> &'static str {
    match code {
        6 => "could not resolve the host",
        7 => "could not connect",
        28 => "timed out",
        35 | 51 | 58 | 60 | 77 => "TLS handshake or certificate problem",
        52 => "the server sent an empty reply",
        18 | 56 => "the connection dropped",
        _ => "the transfer failed",
    }
}

fn failure(code: i32, said: &str) -> String {
    if said.is_empty() {
        return format!(
            "the request failed: {} (curl exit {code}); check the address and your network",
            reason(code)
        );
    }
    format!(
        "the request failed: {} (curl exit {code}: {said}); check the address, the proxy and your network",
        reason(code)
    )
}

fn said(stderr: &[u8], url: &str) -> String {
    let text = String::from_utf8_lossy(stderr);
    let Some(line) = text.lines().map(str::trim).rfind(|line| !line.is_empty()) else {
        return String::new();
    };
    let line = match line.strip_prefix("curl: (") {
        Some(rest) => rest.split_once(") ").map_or(rest, |(_, message)| message),
        None => line,
    };
    let line = if url.is_empty() {
        line.to_string()
    } else {
        line.replace(url, "the address")
    };
    line.chars()
        .filter(|c| !c.is_control())
        .take(SAID_MOST)
        .collect()
}

fn parse_head(block: &[u8]) -> Option<Head> {
    let text = String::from_utf8_lossy(block);
    let mut lines = text.split("\r\n");
    let first = lines.next()?;
    let status = first.split_whitespace().nth(1)?.parse().ok()?;
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_string(), value.trim().to_string()))
        .collect();
    Some(Head { status, headers })
}

fn interim(block: &[u8], head: &Head) -> bool {
    head.status < 200
        || String::from_utf8_lossy(block)
            .to_ascii_lowercase()
            .contains("connection established")
}

#[derive(Default)]
struct Reading {
    head: Option<Head>,
    pending: Vec<u8>,
}

impl Reading {
    fn feed(&mut self, data: &[u8], chunks: Chunks) -> bool {
        if let Some(head) = &self.head {
            return chunks(head, data);
        }
        self.pending.extend_from_slice(data);
        while let Some(at) = self.pending.windows(4).position(|w| w == SEPARATOR) {
            let rest = self.pending.split_off(at + SEPARATOR.len());
            let block = std::mem::replace(&mut self.pending, rest);
            let Some(head) = parse_head(&block[..at]) else {
                return false;
            };
            if interim(&block, &head) {
                continue;
            }
            let rest = std::mem::take(&mut self.pending);
            let go = rest.is_empty() || chunks(&head, &rest);
            self.head = Some(head);
            return go;
        }
        true
    }
}

fn pump(out: &mut impl Read, chunks: Chunks) -> (Reading, bool) {
    let mut reading = Reading::default();
    let mut buffer = vec![0u8; BUFFER];
    loop {
        match out.read(&mut buffer) {
            Ok(0) | Err(_) => return (reading, false),
            Ok(count) => {
                if !reading.feed(&buffer[..count], chunks) {
                    return (reading, true);
                }
            }
        }
    }
}

pub fn exchange(call: &Call, chunks: Chunks) -> Result<Head, String> {
    run(call, chunks, false)
}

pub fn window(call: &Call, chunks: Chunks) -> Result<Head, String> {
    run(call, chunks, true)
}

fn run(call: &Call, chunks: Chunks, closes_on_time: bool) -> Result<Head, String> {
    let mut child = spawn(&exchange_config(call)?)?;
    let mut out = child
        .stdout
        .take()
        .ok_or("could not read the response; try again")?;
    let mut err = child.stderr.take();
    let (reading, stopped) = pump(&mut out, chunks);
    let mut stderr = Vec::new();
    if stopped {
        let _ = child.kill();
    } else if let Some(err) = err.as_mut() {
        let _ = err.read_to_end(&mut stderr);
    }
    let code = child
        .wait()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(-1);
    match reading.head {
        Some(head) if stopped || code == 0 || (closes_on_time && code == TIMED_OUT) => Ok(head),
        _ => Err(failure(code, &said(&stderr, call.url))),
    }
}

#[cfg(test)]
mod tests {
    use super::{Reading, exchange_config, failure, said};
    use sdk::ports::Head;

    fn read(parts: &[&[u8]]) -> (u16, String) {
        let mut reading = Reading::default();
        let mut body = Vec::new();
        for part in parts {
            reading.feed(part, &mut |_: &Head, bytes: &[u8]| {
                body.extend_from_slice(bytes);
                true
            });
        }
        let status = reading.head.map_or(0, |head| head.status);
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    #[test]
    fn a_proxy_tunnel_answer_in_any_case_is_skipped_and_the_service_answer_is_read() {
        for tunnel in [
            "HTTP/1.1 200 Connection Established",
            "HTTP/1.0 200 connection established",
        ] {
            let first = format!("{tunnel}\r\nProxy-Agent: corp\r\n\r\nHTTP/2 201\r\n");
            let (status, body) = read(&[
                first.as_bytes(),
                b"content-type: application/json\r\n\r\n{\"a\":1}",
            ]);
            assert_eq!((status, body.as_str()), (201, r#"{"a":1}"#), "{tunnel}");
        }
    }

    #[test]
    fn curl_is_told_to_leave_the_proxy_answer_out() {
        let headers = Vec::new();
        let call = super::Call {
            method: "POST",
            url: "https://oidc.us-east-1.amazonaws.com/client/register",
            headers: &headers,
            body: Some("{}"),
            upload: None,
            seconds: None,
        };
        let config = exchange_config(&call).unwrap_or_default();
        assert!(config.contains("\nsuppress-connect-headers\n"), "{config}");
    }

    #[test]
    fn what_curl_said_is_its_last_line_without_the_exit_prefix() {
        let stderr = b"\ncurl: (56) CONNECT tunnel failed, response 407\n";
        assert_eq!(
            said(stderr, "https://sonar.corp"),
            "CONNECT tunnel failed, response 407"
        );
    }

    #[test]
    fn what_curl_said_never_repeats_the_address_asked_and_stays_short() {
        let url = "https://sonar.corp/api/users/current?token=x";
        let stderr = format!("curl: (3) URL rejected: {url} {}", "y".repeat(900));
        let found = said(stderr.as_bytes(), url);
        assert!(!found.contains("token=x"), "{found}");
        assert!(found.starts_with("URL rejected: the address"));
        assert_eq!(found.chars().count(), super::SAID_MOST);
    }

    #[test]
    fn a_failure_names_curls_words_and_the_proxy_only_when_curl_said_something() {
        assert_eq!(
            failure(56, "CONNECT tunnel failed, response 407"),
            "the request failed: the connection dropped (curl exit 56: CONNECT tunnel failed, response 407); check the address, the proxy and your network"
        );
        assert_eq!(
            failure(56, ""),
            "the request failed: the connection dropped (curl exit 56); check the address and your network"
        );
    }
}
