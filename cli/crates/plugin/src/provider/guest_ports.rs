use crate::codec::{Fields, Wire, pairs};
use crate::peer::Peer;
use json::Value;
use sdk::ports::{
    Arrival, Browser, Callback, Chunks, Clock, Handoff, Head, Headers, Http, Listening, Random,
    Reply,
};

pub struct Lent<'a> {
    peer: &'a Peer,
    within: u64,
}

impl<'a> Lent<'a> {
    pub fn new(peer: &'a Peer, within: u64) -> Lent<'a> {
        Lent { peer, within }
    }

    pub(crate) fn ask(&self, method: &str, params: Fields) -> Result<Value, String> {
        let refuse = |asked: &str, _: &Value| {
            Err(crate::peer::Fault::from(format!(
                "a provider plugin serves no {asked} while it waits on the program"
            )))
        };
        Ok(self
            .peer
            .call(method, params.done(), Some(self.within), &refuse)?)
    }

    pub(crate) fn ask_for<T: Wire>(&self, method: &str, params: Fields) -> Result<T, String> {
        T::take(&self.ask(method, params)?).map_err(|error| format!("{method}: {error}"))
    }

    fn done(&self, method: &str, params: Fields) -> Result<(), String> {
        self.ask(method, params).map(|_| ())
    }
}

fn sent(url: &str, headers: &Headers) -> Fields {
    Fields::new()
        .with("url", &url.to_string())
        .value("headers", pairs(headers))
}

impl Http for Lent<'_> {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        self.ask_for(
            "http.post",
            sent(url, headers).with("body", &body.to_string()),
        )
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        self.ask_for("http.get", sent(url, headers))
    }

    fn put(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        self.ask_for(
            "http.put",
            sent(url, headers).with("body", &body.to_string()),
        )
    }

    fn post_bytes(&self, url: &str, headers: &Headers, body: &[u8]) -> Result<Reply, String> {
        let body = encoding::base64::encode(body);
        self.ask_for("http.post_bytes", sent(url, headers).with("body", &body))
    }

    fn post_within(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        seconds: u64,
    ) -> Result<Reply, String> {
        let params = sent(url, headers)
            .with("body", &body.to_string())
            .with("seconds", &seconds);
        self.ask_for("http.post_within", params)
    }

    fn stream(&self, _: &str, _: &Headers, _: &str, _: Chunks) -> Result<Head, String> {
        Err("a provider plugin cannot stream through the program; the program streams the turn itself".to_string())
    }
}

impl Clock for Lent<'_> {
    fn now_ms(&self) -> i64 {
        let now = self.ask("clock.now_ms", Fields::new());
        now.ok().and_then(|value| value.as_f64()).unwrap_or(0.0) as i64
    }

    fn sleep(&self, seconds: u64) {
        let _ = self.ask("clock.sleep", Fields::new().with("seconds", &seconds));
    }
}

impl Random for Lent<'_> {
    fn token(&self, length: usize) -> String {
        let params = Fields::new().with("length", &(length as u64));
        self.ask_for("random.token", params).unwrap_or_default()
    }

    fn uuid(&self) -> String {
        self.ask_for("random.uuid", Fields::new())
            .unwrap_or_default()
    }
}

impl Browser for Lent<'_> {
    fn open(&self, url: &str, code: Option<&str>) -> Result<(), String> {
        let params = Fields::new()
            .with("url", &url.to_string())
            .with("code", &code.map(str::to_string));
        self.done("browser.open", params)
    }
}

fn slot(name: &str, value: usize) -> Fields {
    Fields::new().with(name, &(value as u64))
}

impl Callback for Lent<'_> {
    fn listen(&self, port: u16, path: &str) -> Result<Listening, String> {
        let params = Fields::new()
            .with("port", &u64::from(port))
            .with("path", &path.to_string());
        self.ask_for("callback.listen", params)
    }

    fn handed(&self, listener: usize, handoff: &Handoff) -> Result<String, String> {
        let params = slot("listener", listener).with("handoff", handoff);
        self.ask_for("callback.handed", params)
    }

    fn next(&self, listener: usize, state: &str, others: &[&str]) -> Result<Arrival, String> {
        let others: Vec<String> = others.iter().map(|each| each.to_string()).collect();
        let params = slot("listener", listener)
            .with("state", &state.to_string())
            .with("others", &others);
        self.ask_for("callback.next", params)
    }

    fn code(&self, answer: usize) -> Result<String, String> {
        self.ask_for("callback.code", slot("answer", answer))
    }

    fn redirect(&self, answer: usize, to: &str) -> Result<(), String> {
        let params = slot("answer", answer).with("to", &to.to_string());
        self.done("callback.redirect", params)
    }

    fn confirm(&self, answer: usize, text: &str) -> Result<bool, String> {
        let params = slot("answer", answer).with("text", &text.to_string());
        self.ask_for("callback.confirm", params)
    }

    fn finish(&self, answer: usize, error: Option<&str>) -> Result<(), String> {
        let params = slot("answer", answer).with("error", &error.map(str::to_string));
        self.done("callback.finish", params)
    }

    fn cancel(&self, cancelled: bool) {
        let _ = self.ask(
            "callback.cancel",
            Fields::new().with("cancelled", &cancelled),
        );
    }

    fn cancelled(&self) -> bool {
        self.ask_for("callback.cancelled", Fields::new())
            .unwrap_or(false)
    }
}
