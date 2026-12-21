use super::Screen;
use commands::voice::Place;
use remote::{Answer, Asked};
use sdk::ports::{Chunks, Head, Headers, Http, Reply};
use std::io::Write;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use words::tr;

const SILENT: Duration = Duration::from_secs(600);
const LOOK: Duration = Duration::from_secs(1);

pub type Runs<'s> = Box<dyn Fn() -> Place + Send + Sync + 's>;

pub struct Reach<'s, W: Write + Send + 'static> {
    real: &'s dyn Http,
    screen: &'s Screen<W>,
    runs: Runs<'s>,
}

fn base() -> String {
    format!("http://127.0.0.1:{}", providers::local::PORT)
}

fn stopped() -> String {
    tr!("the computer you connect from stopped answering for the local model; connect again and retry")
        .to_string()
}

fn head(status: u16) -> Head {
    let kind = match status {
        200 => "text/event-stream",
        _ => "application/json",
    };
    Head {
        status,
        headers: vec![("content-type".to_string(), kind.to_string())],
    }
}

impl<'s, W: Write + Send + 'static> Reach<'s, W> {
    pub fn new(real: &'s dyn Http, screen: &'s Screen<W>, runs: Runs<'s>) -> Self {
        Reach { real, screen, runs }
    }

    fn far(&self, url: &str) -> Result<Option<(u64, String)>, String> {
        let Some(path) = url.strip_prefix(&base()) else {
            return Ok(None);
        };
        if (self.runs)() == Place::Server {
            return Ok(None);
        }
        let Some(phone) = self.screen.holder() else {
            return Ok(None);
        };
        let seat = self.screen.mirrors.find(phone).and_then(|each| each.seat);
        match seat {
            Some(seat) if seat.echoes && seat.thinks => Ok(Some((phone, path.to_string()))),
            Some(seat) if seat.echoes => Err(tr!(
                "the local model is not on the computer you connect from yet; run {} model download there, or choose Local model runs on the server in /config",
                sys::brand::name()
            )),
            _ => Ok(None),
        }
    }

    fn asked(
        &self,
        phone: u64,
        asked: (&str, String, &str),
        chunks: Chunks,
    ) -> Result<Head, String> {
        let asks = &self.screen.mirrors.asks;
        let (id, answers) = asks.open(phone);
        let (method, path, body) = asked;
        self.screen.remote.ask_to(
            phone,
            &Asked {
                id,
                method: method.to_string(),
                path,
                body: body.to_string(),
            },
        );
        let answered = self.answered((phone, id), &answers, chunks);
        asks.close(id);
        answered
    }

    fn answered(
        &self,
        (phone, id): (u64, u64),
        answers: &Receiver<Answer>,
        chunks: Chunks,
    ) -> Result<Head, String> {
        let (mut first, mut heard) = (None, Instant::now());
        loop {
            match answers.recv_timeout(LOOK) {
                Ok(answer) => {
                    heard = Instant::now();
                    let head = first.get_or_insert_with(|| head(answer.status));
                    let data = answer.data.as_bytes();
                    if !data.is_empty() && !chunks(head, data) {
                        self.screen.remote.unask_to(phone, id);
                        return Ok(head.clone());
                    }
                    if answer.done {
                        return Ok(head.clone());
                    }
                }
                Err(RecvTimeoutError::Timeout)
                    if self.screen.mirrors.find(phone).is_some() && heard.elapsed() < SILENT => {}
                Err(_) => {
                    self.screen.remote.unask_to(phone, id);
                    return Err(stopped());
                }
            }
        }
    }

    fn whole(&self, phone: u64, asked: (&str, String, &str)) -> Result<Reply, String> {
        let mut body = Vec::new();
        let head = self.asked(phone, asked, &mut |_, data| {
            body.extend_from_slice(data);
            true
        })?;
        Ok(Reply {
            status: head.status,
            body: String::from_utf8_lossy(&body).into_owned(),
        })
    }
}

impl<W: Write + Send + 'static> Http for Reach<'_, W> {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        match self.far(url)? {
            Some((phone, path)) => self.whole(phone, ("POST", path, body)),
            None => self.real.post(url, headers, body),
        }
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        match self.far(url)? {
            Some((phone, path)) => self.whole(phone, ("GET", path, "")),
            None => self.real.get(url, headers),
        }
    }

    fn put(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        self.real.put(url, headers, body)
    }

    fn post_bytes(&self, url: &str, headers: &Headers, body: &[u8]) -> Result<Reply, String> {
        self.real.post_bytes(url, headers, body)
    }

    fn post_within(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        seconds: u64,
    ) -> Result<Reply, String> {
        match self.far(url)? {
            Some((phone, path)) => self.whole(phone, ("POST", path, body)),
            None => self.real.post_within(url, headers, body, seconds),
        }
    }

    fn stream(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        match self.far(url)? {
            Some((phone, path)) => self.asked(phone, ("POST", path, body), chunks),
            None => self.real.stream(url, headers, body, chunks),
        }
    }

    fn stream_within(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        seconds: u64,
        chunks: Chunks,
    ) -> Result<Head, String> {
        match self.far(url)? {
            Some((phone, path)) => self.asked(phone, ("POST", path, body), chunks),
            None => self.real.stream_within(url, headers, body, seconds, chunks),
        }
    }
}

impl<W: Write + Send + 'static> Screen<W> {
    pub fn reach<'s>(&'s self, real: &'s dyn Http, runs: Runs<'s>) -> Reach<'s, W> {
        Reach::new(real, self, runs)
    }
}

#[cfg(test)]
mod tests;
