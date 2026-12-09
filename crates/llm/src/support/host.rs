use sdk::ports::{Arrival, Browser, Callback, Chunks, Clock, Head, Http, Listening, Random, Reply};
use sdk::{Ctx, Platform, Setting, Settings};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq)]
pub struct Sent {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

#[derive(Default)]
pub struct FakeHost {
    replies: RefCell<VecDeque<(u16, String)>>,
    visits: RefCell<VecDeque<(String, String)>>,
    answers: RefCell<Vec<Option<(String, String)>>>,
    listeners: RefCell<Vec<(u16, String)>>,
    pub sent: RefCell<Vec<Sent>>,
    pub opened: RefCell<Vec<(String, Option<String>)>>,
    pub waits: RefCell<Vec<u64>>,
    pub answered: RefCell<Vec<String>>,
    now: Cell<i64>,
    count: Cell<u32>,
}

impl FakeHost {
    pub fn reply(self, status: u16, body: &str) -> Self {
        self.replies
            .borrow_mut()
            .push_back((status, body.to_string()));
        self
    }

    pub fn visit(self, path: &str, query: &str) -> Self {
        self.visits
            .borrow_mut()
            .push_back((path.to_string(), query.to_string()));
        self
    }

    pub fn at(self, now_ms: i64) -> Self {
        self.now.set(now_ms);
        self
    }

    pub fn left(&self) -> usize {
        self.replies.borrow().len()
    }

    pub fn first(&self) -> Sent {
        self.sent.borrow().first().cloned().unwrap_or(Sent {
            method: "",
            url: String::new(),
            headers: Vec::new(),
            body: String::new(),
        })
    }

    fn handle(
        &self,
        method: &'static str,
        url: &str,
        headers: &[(String, String)],
        body: &str,
    ) -> Result<Reply, String> {
        self.sent.borrow_mut().push(Sent {
            method,
            url: url.to_string(),
            headers: headers.to_vec(),
            body: body.to_string(),
        });
        let (status, body) = self
            .replies
            .borrow_mut()
            .pop_front()
            .ok_or("no reply scripted")?;
        Ok(Reply { status, body })
    }
}

impl Http for FakeHost {
    fn post(&self, url: &str, headers: &[(String, String)], body: &str) -> Result<Reply, String> {
        self.handle("POST", url, headers, body)
    }

    fn get(&self, url: &str, headers: &[(String, String)]) -> Result<Reply, String> {
        self.handle("GET", url, headers, "")
    }

    fn stream(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        let reply = self.handle("POST", url, headers, body)?;
        let head = Head {
            status: reply.status,
            headers: Vec::new(),
        };
        chunks(&head, reply.body.as_bytes());
        Ok(head)
    }
}

impl Clock for FakeHost {
    fn now_ms(&self) -> i64 {
        self.now.get()
    }

    fn sleep(&self, seconds: u64) {
        self.waits.borrow_mut().push(seconds);
    }
}

impl Random for FakeHost {
    fn token(&self, length: usize) -> String {
        self.count.set(self.count.get() + 1);
        format!("r{}x{length}", self.count.get())
    }

    fn uuid(&self) -> String {
        "00000000-0000-4000-8000-0000000000aa".to_string()
    }
}

impl Browser for FakeHost {
    fn open(&self, url: &str, code: Option<&str>) -> Result<(), String> {
        self.opened
            .borrow_mut()
            .push((url.to_string(), code.map(str::to_string)));
        Ok(())
    }
}

impl Callback for FakeHost {
    fn listen(&self, port: u16, path: &str) -> Result<Listening, String> {
        let port = if port == 0 { 7 } else { port };
        self.listeners.borrow_mut().push((port, path.to_string()));
        Ok(Listening {
            listener: self.listeners.borrow().len() - 1,
            redirect: format!("http://localhost:{port}{path}"),
            port,
        })
    }

    fn next(&self, listener: usize, _state: &str, _others: &[&str]) -> Result<Arrival, String> {
        if self.listeners.borrow().get(listener).is_none() {
            return Err("no such callback listener".to_string());
        }
        let (path, query) = self
            .visits
            .borrow_mut()
            .pop_front()
            .ok_or("the sign-in timed out")?;
        self.answers
            .borrow_mut()
            .push(Some((path.clone(), query.clone())));
        Ok(Arrival {
            answer: self.answers.borrow().len() - 1,
            path,
            query,
        })
    }

    fn code(&self, answer: usize) -> Result<String, String> {
        let answers = self.answers.borrow();
        let (_, query) = answers
            .get(answer)
            .cloned()
            .flatten()
            .ok_or("the callback was already answered")?;
        crate::support::oauth::query_value(&query, "code")
            .ok_or_else(|| "the sign-in returned no code".to_string())
    }

    fn redirect(&self, answer: usize, to: &str) -> Result<(), String> {
        self.close(answer)?;
        self.answered.borrow_mut().push(format!("redirect {to}"));
        Ok(())
    }

    fn finish(&self, answer: usize, error: Option<&str>) -> Result<(), String> {
        self.close(answer)?;
        self.answered
            .borrow_mut()
            .push(error.map_or("done".to_string(), |text| format!("failed {text}")));
        Ok(())
    }
}

impl FakeHost {
    fn close(&self, answer: usize) -> Result<(), String> {
        let mut answers = self.answers.borrow_mut();
        match answers.get_mut(answer) {
            Some(slot @ Some(_)) => {
                *slot = None;
                Ok(())
            }
            _ => Err("the callback was already answered".to_string()),
        }
    }
}

pub struct Env {
    pub host: FakeHost,
    pub settings: Settings,
    pub platform: Platform,
}

impl Env {
    pub fn new(schema: &[Setting], host: FakeHost) -> Self {
        Env {
            host,
            settings: Settings::from_defaults(schema),
            platform: Platform {
                os: "linux".to_string(),
                arch: "x86_64".to_string(),
            },
        }
    }

    pub fn ctx(&self) -> Ctx<'_> {
        Ctx {
            settings: &self.settings,
            platform: &self.platform,
            http: &self.host,
            clock: &self.host,
            random: &self.host,
            browser: &self.host,
            callback: &self.host,
        }
    }
}

pub fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

pub fn subscription() -> sdk::Config {
    let auth = sdk::Tokens {
        access_token: "access-1".to_string(),
        refresh_token: "refresh-1".to_string(),
        account_id: "account-1".to_string(),
        expires_at: Some("2099-01-01T00:00:00Z".to_string()),
        ..sdk::Tokens::default()
    };
    sdk::Config {
        auth: Some(auth),
        ..sdk::Config::default()
    }
}

pub fn keyed(key: &str) -> sdk::Config {
    sdk::Config {
        api_key: key.to_string(),
        ..sdk::Config::default()
    }
}

pub fn model_of(provider: &str, id: &str, caps: sdk::Capabilities) -> sdk::Model {
    let mut model = sdk::Model::new(provider, id, id);
    model.capabilities = Some(caps);
    model
}

pub fn encode(
    provider: &dyn sdk::Provider,
    env: &Env,
    turn: &sdk::Turn,
    model: Option<&sdk::Model>,
    config: &sdk::Config,
) -> Result<sdk::Request, sdk::Refusal> {
    let ctx = env.ctx();
    let base = if config.base_url.is_empty() {
        provider.base(&ctx, config)
    } else {
        config.base_url.trim_end_matches('/').to_string()
    };
    provider.encode(
        &ctx,
        &sdk::EncodeInput {
            turn,
            model,
            config,
            base: &base,
        },
    )
}

pub fn turn_of(model: &str, effort: &str) -> sdk::Turn {
    sdk::Turn {
        model: model.to_string(),
        effort: effort.to_string(),
        ..crate::wires::testing::turn()
    }
}

pub fn classified(
    provider: &dyn sdk::Provider,
    status: u16,
    body: &str,
    headers: &[(String, String)],
) -> sdk::Refusal {
    provider.classify(&sdk::Refused {
        status,
        headers,
        body,
    })
}
