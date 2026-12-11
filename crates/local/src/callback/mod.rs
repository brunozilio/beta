mod handoff;
mod page;
mod visit;

use page::respond;
use sdk::ports::{self, Arrival, Handoff, Listening};
use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};
use visit::{judge, parse, read_head, value_of};

const POLL: Duration = Duration::from_millis(20);
const CANCELLED: &str = "the sign-in was cancelled; start it again when you are ready";

pub struct Callback {
    wait: Duration,
    stopped: AtomicBool,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    listeners: Vec<(TcpListener, String)>,
    answers: Vec<Option<(TcpStream, String)>>,
}

impl Callback {
    pub fn new(wait: Duration) -> Self {
        Callback {
            wait,
            stopped: AtomicBool::new(false),
            inner: Mutex::new(Inner::default()),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, Inner>, String> {
        self.inner
            .lock()
            .map_err(|_| "the callback listener broke; restart the sign-in".to_string())
    }
}

fn accept(
    listener: &TcpListener,
    deadline: Instant,
    stopped: &AtomicBool,
) -> Result<TcpStream, String> {
    loop {
        if stopped.load(Ordering::SeqCst) {
            return Err(CANCELLED.to_string());
        }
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
        if self.stopped.load(Ordering::SeqCst) {
            return Err(CANCELLED.to_string());
        }
        let (socket, path) = self.lock()?.listener(listener)?;
        let deadline = Instant::now() + self.wait;
        loop {
            let mut stream = accept(&socket, deadline, &self.stopped)?;
            let Some(visit) = read_head(&mut stream).as_deref().and_then(parse) else {
                continue;
            };
            match judge(&visit, &path, state, others) {
                Ok(()) => return Ok((stream, visit.query, visit.path)),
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

    fn handed(&self, listener: usize, handoff: &Handoff) -> Result<String, String> {
        if self.stopped.load(Ordering::SeqCst) {
            return Err(CANCELLED.to_string());
        }
        let (socket, _) = self.lock()?.listener(listener)?;
        let deadline = Instant::now() + self.wait;
        loop {
            let mut stream = accept(&socket, deadline, &self.stopped)?;
            let Some(visit) = read_head(&mut stream).as_deref().and_then(parse) else {
                continue;
            };
            if let Some(body) = handoff::served(&mut stream, &visit, handoff) {
                return Ok(body);
            }
        }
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

    fn cancel(&self, cancelled: bool) {
        self.stopped.store(cancelled, Ordering::SeqCst);
        if let Ok(mut inner) = self.lock() {
            *inner = Inner::default();
        }
    }

    fn cancelled(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ports::Callback as _;
    use std::io::{Read, Write};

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
    fn a_cancelled_sign_in_stops_waiting_and_frees_its_port() {
        let callback = callback();
        let listening = callback.listen(0, "/cb").unwrap();
        thread::scope(|scope| {
            let waiting = scope.spawn(|| callback.next(listening.listener, "s1", &[]));
            thread::sleep(Duration::from_millis(50));
            callback.cancel(true);
            assert!(callback.cancelled());
            let error = waiting.join().unwrap().unwrap_err();
            assert!(error.contains("cancelled"), "{error}");
        });
        assert!(callback.lock().unwrap().listeners.is_empty());
        assert!(TcpStream::connect(("127.0.0.1", listening.port)).is_err());
        assert!(
            callback
                .next(listening.listener, "s1", &[])
                .unwrap_err()
                .contains("cancelled")
        );
        callback.cancel(false);
        assert!(!callback.cancelled());
        assert!(callback.listen(0, "/cb").is_ok());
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
    fn only_wrong_states_end_in_a_timeout_and_other_listed_paths_are_accepted() {
        let callback = impatient();
        let listening = callback.listen(0, "/cb").unwrap();
        let _ = visit(listening.port, "/cb?code=x&state=nope", "localhost");
        let error = callback.next(listening.listener, "S1", &[]).unwrap_err();
        assert!(error.contains("timed out"));
        let refused = visit(listening.port, "/other?state=S1", "localhost");
        assert!(callback.next(listening.listener, "S1", &[]).is_err());
        assert!(refused.join().unwrap().starts_with("HTTP/1.1 404"));
        let _ = visit(
            listening.port,
            "/other?login_option=awsidc&state=S1",
            "localhost",
        );
        let arrival = callback
            .next(listening.listener, "S1", &["/other"])
            .unwrap();
        assert_eq!(arrival.path, "/other");
        let _ = visit(listening.port, "/other?login_option=awsidc", "localhost");
        let unstated = callback
            .next(listening.listener, "S1", &["/other"])
            .unwrap();
        assert_eq!(unstated.query, "login_option=awsidc");
        let wrong = visit(listening.port, "/other?state=nope", "localhost");
        assert!(
            callback
                .next(listening.listener, "S1", &["/other"])
                .is_err()
        );
        assert!(wrong.join().unwrap().starts_with("HTTP/1.1 400"));
        let bare = visit(listening.port, "/cb?code=x", "localhost");
        assert!(
            callback
                .next(listening.listener, "S1", &["/other"])
                .is_err()
        );
        assert!(bare.join().unwrap().starts_with("HTTP/1.1 400"));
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

    fn sent(port: u16, request: String) -> thread::JoinHandle<String> {
        thread::spawn(move || {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the listener is up");
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .expect("the timeout is set");
            stream
                .write_all(request.as_bytes())
                .expect("the request is sent");
            let mut reply = String::new();
            let _ = stream.read_to_string(&mut reply);
            reply
        })
    }

    fn request(method: &str, path: &str, origin: &str, body: &str) -> String {
        format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost\r\nOrigin: {origin}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
    }

    #[test]
    fn a_token_is_taken_only_from_the_page_of_the_service_being_connected() {
        let callback = callback();
        let listening = callback.listen(0, "/sonarlint/api/token").unwrap();
        let handoff = Handoff {
            origin: "https://sonar.test".to_string(),
            status: "/sonarlint/api/status".to_string(),
            told: r#"{"ideName":"beta"}"#.to_string(),
            path: "/sonarlint/api/token".to_string(),
        };
        let port = listening.port;
        let visitor = thread::spawn(move || {
            let ask = |method: &str, path: &str, origin: &str, body: &str| {
                let request = request(method, path, origin, body);
                sent(port, request).join().expect("the visit ends")
            };
            [
                ask("OPTIONS", "/sonarlint/api/token", "https://sonar.test", ""),
                ask("GET", "/sonarlint/api/status", "https://sonar.test", ""),
                ask(
                    "POST",
                    "/sonarlint/api/token",
                    "https://evil.test",
                    r#"{"token":"stolen"}"#,
                ),
                ask(
                    "POST",
                    "/sonarlint/api/token",
                    "https://sonar.test",
                    r#"{"token":"squ_1"}"#,
                ),
            ]
        });
        let body = callback.handed(listening.listener, &handoff).unwrap();
        assert_eq!(body, r#"{"token":"squ_1"}"#);
        let [preflight, status, refused, taken] = visitor.join().unwrap();
        assert!(preflight.starts_with("HTTP/1.1 200"), "{preflight}");
        assert!(preflight.contains("access-control-allow-private-network: true"));
        assert!(preflight.contains("access-control-allow-origin: https://sonar.test"));
        assert!(status.starts_with("HTTP/1.1 200") && status.ends_with(r#"{"ideName":"beta"}"#));
        assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
        assert!(taken.starts_with("HTTP/1.1 200"), "{taken}");
    }
}
