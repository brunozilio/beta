use sdk::ports::{self, Arrival, Listening};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

const HEAD_LIMIT: usize = 8192;
const READ_TIMEOUT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);
const STATE_REFUSED: &str = "the state does not match this sign-in; start the sign-in again";

pub struct Callback {
    wait: Duration,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    listeners: Vec<(TcpListener, String)>,
    answers: Vec<Option<(TcpStream, String)>>,
}

struct Visit {
    method: String,
    path: String,
    query: String,
    host: String,
}

impl Callback {
    pub fn new(wait: Duration) -> Self {
        Callback {
            wait,
            inner: Mutex::new(Inner::default()),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, Inner>, String> {
        self.inner
            .lock()
            .map_err(|_| "the callback listener broke; restart the sign-in".to_string())
    }
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes
            .get(at + 1..at + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[at], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (b'+', _) => {
                out.push(b' ');
                at += 1;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn value_of(query: &str, name: &str) -> Option<String> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| decode(key) == name)
        .map(|(_, value)| decode(value))
}

fn read_head(stream: &mut TcpStream) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(READ_TIMEOUT)).ok()?;
    let mut data = Vec::new();
    let mut byte = [0u8; 1];
    while !data.ends_with(b"\r\n\r\n") && data.len() < HEAD_LIMIT {
        stream.read_exact(&mut byte).ok()?;
        data.push(byte[0]);
    }
    data.ends_with(b"\r\n\r\n")
        .then(|| String::from_utf8_lossy(&data).into_owned())
}

fn parse(head: &str) -> Option<Visit> {
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, target) = (first.next()?, first.next()?);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let host = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("host"))
        .map(|(_, value)| value.trim().to_string())
        .unwrap_or_default();
    Some(Visit {
        method: method.to_string(),
        path: path.to_string(),
        query: query.to_string(),
        host,
    })
}

fn loopback(host: &str) -> bool {
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    ["localhost", "127.0.0.1", "[::1]"].contains(&name)
}

fn escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&#39;".to_string(),
            other if other.is_control() => " ".to_string(),
            other => other.to_string(),
        })
        .collect()
}

fn respond(stream: &mut TcpStream, status: &str, extra: &str, text: &str) {
    let body = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>Sign-in</title><p>{}</p>",
        escape(text)
    );
    let reply = format!(
        "HTTP/1.1 {status}\r\n{extra}content-type: text/html; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-store\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(reply.as_bytes());
    let _ = stream.flush();
}

fn accept(listener: &TcpListener, deadline: Instant) -> Result<TcpStream, String> {
    loop {
        match listener.accept() {
            Ok((stream, _)) => return Ok(stream),
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(
                        "the sign-in timed out; start it again and finish in the browser"
                            .to_string(),
                    );
                }
                thread::sleep(POLL);
            }
            Err(error) => {
                return Err(format!(
                    "the callback listener failed: {error}; start the sign-in again"
                ));
            }
        }
    }
}

fn judge(
    visit: &Visit,
    path: &str,
    state: &str,
    others: &[&str],
) -> Result<(), (&'static str, &'static str)> {
    if visit.method != "GET" || visit.path != path {
        return Err(("404 Not Found", "Not found."));
    }
    if !loopback(&visit.host) {
        return Err(("400 Bad Request", "Use the address the sign-in gave you."));
    }
    let given = value_of(&visit.query, "state").unwrap_or_default();
    if !given.is_empty() && (given == state || others.contains(&given.as_str())) {
        Ok(())
    } else {
        Err(("400 Bad Request", STATE_REFUSED))
    }
}

impl Inner {
    fn listener(&self, at: usize) -> Result<(TcpListener, String), String> {
        let (listener, path) = self
            .listeners
            .get(at)
            .ok_or("no such callback listener; call listen first")?;
        let cloned = listener.try_clone().map_err(|error| {
            format!("the callback listener failed: {error}; start the sign-in again")
        })?;
        Ok((cloned, path.clone()))
    }

    fn answer(&mut self, answer: usize) -> Result<(TcpStream, String), String> {
        self.answers
            .get_mut(answer)
            .and_then(Option::take)
            .ok_or_else(|| "the callback was already answered".to_string())
    }
}

fn valid_path(path: &str) -> Result<(), String> {
    if path.starts_with('/')
        && !path.contains('?')
        && !path.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        Ok(())
    } else {
        Err(
            "the callback path must start with / and have no spaces or query; fix callback_path"
                .to_string(),
        )
    }
}

impl Callback {
    fn wait_for(
        &self,
        listener: usize,
        state: &str,
        others: &[&str],
    ) -> Result<(TcpStream, String, String), String> {
        if state.is_empty() {
            return Err("the sign-in has no state to check; start it again".to_string());
        }
        let (socket, path) = self.lock()?.listener(listener)?;
        let deadline = Instant::now() + self.wait;
        loop {
            let mut stream = accept(&socket, deadline)?;
            let Some(visit) = read_head(&mut stream).as_deref().and_then(parse) else {
                continue;
            };
            match judge(&visit, &path, state, others) {
                Ok(()) => return Ok((stream, visit.query, path)),
                Err((status, text)) => respond(&mut stream, status, "", text),
            }
        }
    }
}

impl ports::Callback for Callback {
    fn listen(&self, port: u16, path: &str) -> Result<Listening, String> {
        valid_path(path)?;
        let socket = TcpListener::bind(("127.0.0.1", port))
            .map_err(|error| format!("could not listen on 127.0.0.1:{port}: {error}; pick another callback_port or free it"))?;
        socket
            .set_nonblocking(true)
            .map_err(|error| format!("could not listen: {error}; try again"))?;
        let port = socket
            .local_addr()
            .map_err(|error| format!("could not listen: {error}; try again"))?
            .port();
        let mut inner = self.lock()?;
        inner.listeners.push((socket, path.to_string()));
        Ok(Listening {
            listener: inner.listeners.len() - 1,
            redirect: format!("http://localhost:{port}{path}"),
            port,
        })
    }

    fn next(&self, listener: usize, state: &str, others: &[&str]) -> Result<Arrival, String> {
        let (stream, query, path) = self.wait_for(listener, state, others)?;
        let mut inner = self.lock()?;
        inner.answers.push(Some((stream, query.clone())));
        Ok(Arrival {
            answer: inner.answers.len() - 1,
            path,
            query,
        })
    }

    fn code(&self, answer: usize) -> Result<String, String> {
        let inner = self.lock()?;
        let (_, query) = inner
            .answers
            .get(answer)
            .and_then(Option::as_ref)
            .ok_or("the callback was already answered")?;
        value_of(query, "code")
            .filter(|code| !code.is_empty())
            .ok_or_else(|| "the sign-in returned no code; start the sign-in again".to_string())
    }

    fn redirect(&self, answer: usize, to: &str) -> Result<(), String> {
        let web = to.starts_with("http://") || to.starts_with("https://");
        if !web || to.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err(
                "the redirect must be a single-line http:// or https:// address".to_string(),
            );
        }
        let (mut stream, _) = self.lock()?.answer(answer)?;
        respond(
            &mut stream,
            "302 Found",
            &format!("location: {to}\r\n"),
            "Redirecting.",
        );
        Ok(())
    }

    fn finish(&self, answer: usize, error: Option<&str>) -> Result<(), String> {
        let (mut stream, _) = self.lock()?.answer(answer)?;
        match error {
            None => respond(
                &mut stream,
                "200 OK",
                "",
                "Signed in. You can close this tab.",
            ),
            Some(text) => respond(
                &mut stream,
                "200 OK",
                "",
                &format!("Sign-in failed: {text}"),
            ),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ports::Callback as _;

    fn callback() -> Callback {
        Callback::new(Duration::from_secs(5))
    }

    fn impatient() -> Callback {
        Callback::new(Duration::from_secs(2))
    }

    fn visit(port: u16, target: &str, host: &str) -> thread::JoinHandle<String> {
        let target = target.to_string();
        let host = host.to_string();
        thread::spawn(move || {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the listener is up");
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .expect("the timeout is set");
            let request = format!("GET {target} HTTP/1.1\r\nHost: {host}\r\n\r\n");
            stream
                .write_all(request.as_bytes())
                .expect("the request is sent");
            let mut reply = String::new();
            let _ = stream.read_to_string(&mut reply);
            reply
        })
    }

    #[test]
    fn listen_binds_loopback_and_names_the_redirect() {
        let callback = callback();
        let listening = callback.listen(0, "/cb").unwrap();
        assert_ne!(listening.port, 0);
        assert_eq!(
            listening.redirect,
            format!("http://localhost:{}/cb", listening.port)
        );
        let (socket, _) = callback
            .lock()
            .unwrap()
            .listener(listening.listener)
            .unwrap();
        assert!(socket.local_addr().unwrap().ip().is_loopback());
        assert!(callback.listen(0, "cb").is_err());
        assert!(callback.listen(0, "/a b").is_err());
    }

    #[test]
    fn a_redirect_with_the_right_state_arrives_and_is_answered_once() {
        let callback = callback();
        let listening = callback.listen(0, "/cb").unwrap();
        let client = visit(
            listening.port,
            "/cb?code=a%20b%2Bc&state=S1",
            "localhost:1455",
        );
        let arrival = callback.next(listening.listener, "S1", &[]).unwrap();
        assert_eq!(
            (arrival.path.as_str(), arrival.query.as_str()),
            ("/cb", "code=a%20b%2Bc&state=S1")
        );
        assert_eq!(callback.code(arrival.answer).unwrap(), "a b+c");
        callback.finish(arrival.answer, None).unwrap();
        assert!(client.join().unwrap().contains("Signed in"));
        assert!(callback.finish(arrival.answer, None).is_err());
        assert!(callback.code(arrival.answer).is_err());
    }

    #[test]
    fn a_wrong_state_is_refused_and_the_right_one_still_gets_through() {
        let callback = callback();
        let listening = callback.listen(0, "/cb").unwrap();
        let port = listening.port;
        let arrival = thread::scope(|scope| {
            let waiting = scope.spawn(|| callback.next(listening.listener, "S1", &[]));
            let wrong = visit(port, "/cb?code=evil&state=nope", "127.0.0.1")
                .join()
                .unwrap();
            let missing = visit(port, "/cb?code=evil", "127.0.0.1").join().unwrap();
            assert!(wrong.starts_with("HTTP/1.1 400") && missing.starts_with("HTTP/1.1 400"));
            let right = visit(port, "/cb?code=good&state=S1", "127.0.0.1");
            let arrival = waiting.join().unwrap().unwrap();
            assert_eq!(callback.code(arrival.answer).unwrap(), "good");
            callback.finish(arrival.answer, None).unwrap();
            assert!(right.join().unwrap().starts_with("HTTP/1.1 200"));
            arrival
        });
        assert!(callback.finish(arrival.answer, None).is_err());
    }

    #[test]
    fn only_wrong_states_end_in_a_timeout_and_other_listed_states_are_accepted() {
        let callback = impatient();
        let listening = callback.listen(0, "/cb").unwrap();
        let _ = visit(listening.port, "/cb?code=x&state=nope", "localhost");
        let error = callback.next(listening.listener, "S1", &[]).unwrap_err();
        assert!(error.contains("timed out"));
        let _ = visit(listening.port, "/cb?code=x&state=S2", "localhost");
        assert!(callback.next(listening.listener, "S1", &["S2"]).is_ok());
        assert!(callback.next(listening.listener, "", &[]).is_err());
        assert!(callback.next(99, "S1", &[]).is_err());
    }

    #[test]
    fn foreign_hosts_other_paths_and_other_methods_are_not_answered_as_a_sign_in() {
        let callback = impatient();
        let listening = callback.listen(0, "/cb").unwrap();
        let foreign = visit(listening.port, "/cb?code=x&state=S1", "evil.example");
        let other = visit(listening.port, "/favicon.ico", "localhost");
        assert!(callback.next(listening.listener, "S1", &[]).is_err());
        assert!(foreign.join().unwrap().starts_with("HTTP/1.1 400"));
        assert!(other.join().unwrap().starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn redirect_sends_the_browser_on_and_finish_escapes_the_error() {
        let callback = callback();
        let listening = callback.listen(0, "/cb").unwrap();
        let first = visit(listening.port, "/cb?code=a&state=S", "localhost");
        let one = callback.next(listening.listener, "S", &[]).unwrap();
        assert!(
            callback
                .redirect(one.answer, "javascript:alert(1)")
                .is_err()
        );
        callback
            .redirect(one.answer, "https://example.com/done")
            .unwrap();
        assert!(
            first
                .join()
                .unwrap()
                .contains("location: https://example.com/done")
        );
        let second = visit(listening.port, "/cb?error=denied&state=S", "localhost");
        let two = callback.next(listening.listener, "S", &[]).unwrap();
        assert!(callback.code(two.answer).is_err());
        callback.finish(two.answer, Some("<b>bad</b>")).unwrap();
        let page = second.join().unwrap();
        assert!(page.contains("&lt;b&gt;bad&lt;/b&gt;") && !page.contains("<b>"));
    }
}
