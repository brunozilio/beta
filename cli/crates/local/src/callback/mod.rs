mod confirm;
mod handoff;
mod page;
mod pasted;
mod visit;

use confirm::Question;
use machine::random::Random;
use page::respond;
use sdk::ports::{self, Arrival, Handoff, Listening, Random as _};
use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};
use visit::{judge, parse, read_head, value_of};

const POLL: Duration = Duration::from_millis(20);
const CANCELLED: &str = "the sign-in was cancelled; start it again when you are ready";
const TIMED_OUT: &str = "the sign-in timed out; start it again and finish in the browser";
const ANSWERED: &str = "the callback was already answered";
const TOKEN: usize = 32;

struct Held {
    stream: TcpStream,
    query: String,
    path: String,
    listener: usize,
}

pub struct Callback {
    wait: Duration,
    stopped: AtomicBool,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    listeners: Vec<(TcpListener, String)>,
    answers: Vec<Option<Held>>,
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
) -> Result<Option<TcpStream>, String> {
    loop {
        if stopped.load(Ordering::SeqCst) {
            return Err(CANCELLED.to_string());
        }
        match listener.accept() {
            Ok((stream, _)) => return Ok(Some(stream)),
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Ok(None);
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

    fn answer(&mut self, answer: usize) -> Result<Held, String> {
        self.answers
            .get_mut(answer)
            .and_then(Option::take)
            .ok_or_else(|| ANSWERED.to_string())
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
    fn held(&self, listener: usize) -> Result<(TcpListener, String), String> {
        let inner = self.lock()?;
        if self.stopped.load(Ordering::SeqCst) {
            return Err(CANCELLED.to_string());
        }
        inner.listener(listener)
    }

    fn wait_for(
        &self,
        listener: usize,
        state: &str,
        others: &[&str],
    ) -> Result<(TcpStream, String, String), String> {
        if state.is_empty() {
            return Err("the sign-in has no state to check; start it again".to_string());
        }
        let (socket, path) = self.held(listener)?;
        let deadline = Instant::now() + self.wait;
        loop {
            let mut stream = accept(&socket, deadline, &self.stopped)?.ok_or(TIMED_OUT)?;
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
        let (socket, _) = self.held(listener)?;
        let deadline = Instant::now() + self.wait;
        loop {
            let mut stream = accept(&socket, deadline, &self.stopped)?.ok_or(TIMED_OUT)?;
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
        inner.answers.push(Some(Held {
            stream,
            query: query.clone(),
            path: path.clone(),
            listener,
        }));
        Ok(Arrival {
            answer: inner.answers.len() - 1,
            path,
            query,
        })
    }

    fn code(&self, answer: usize) -> Result<String, String> {
        let inner = self.lock()?;
        let held = inner
            .answers
            .get(answer)
            .and_then(Option::as_ref)
            .ok_or(ANSWERED)?;
        value_of(&held.query, "code")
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
        let mut held = self.lock()?.answer(answer)?;
        respond(
            &mut held.stream,
            "302 Found",
            &format!("location: {to}\r\n"),
            "Redirecting.",
        );
        Ok(())
    }

    fn confirm(&self, answer: usize, text: &str) -> Result<bool, String> {
        let mut held = self.lock()?.answer(answer)?;
        let (socket, _) = self.held(held.listener)?;
        let token = Random.token(TOKEN);
        if token.len() != TOKEN {
            return Err(
                "this machine gave no random token to ask you with; start the sign-in again"
                    .to_string(),
            );
        }
        let question = Question {
            path: &held.path,
            text,
            token: &token,
        };
        confirm::ask(&mut held.stream, &question);
        let deadline = Instant::now() + self.wait;
        let Some((stream, agreed)) =
            confirm::answered(&socket, deadline, &self.stopped, &question)?
        else {
            return Ok(false);
        };
        held.stream = stream;
        if let Some(kept) = self.lock()?.answers.get_mut(answer) {
            *kept = Some(held);
        }
        Ok(agreed)
    }

    fn finish(&self, answer: usize, error: Option<&str>) -> Result<(), String> {
        let mut held = self.lock()?.answer(answer)?;
        let stream = &mut held.stream;
        match error {
            None => respond(stream, "200 OK", "", "Signed in. You can close this tab."),
            Some(text) => respond(stream, "200 OK", "", &format!("Sign-in failed: {text}")),
        }
        Ok(())
    }

    fn pasted(&self, address: &str) -> Result<(), String> {
        let visit = pasted::visit(address)?;
        let listening = |(socket, _): &(TcpListener, String)| {
            let at = socket.local_addr();
            at.is_ok_and(|at| at.port() == visit.port)
        };
        if !self.lock()?.listeners.iter().any(listening) {
            return Err(pasted::FOREIGN.to_string());
        }
        pasted::deliver(&visit)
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
mod tests;
