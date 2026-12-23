use super::Screen;
use super::far::exchange;
use commands::voice::Place;
use sdk::ports::{Chunks, Head, Headers, Http, Reply};
use std::io::Write;
use words::tr;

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
        let (method, path, body) = asked;
        let link = (&self.screen.remote, &*self.screen.mirrors);
        let asked = (method, path.as_str(), body);
        exchange(link, phone, asked, chunks, &|| false).map_err(|_| stopped())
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
