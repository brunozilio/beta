use crate::event::{Event, Frame, Framing, Refusal, State};
use crate::model::{Call, Config, Hit, Local, Model, Page, Plan, Tokens};
use crate::ports::{Browser, Callback, Clock, Http, Installer, Process, Random};
use crate::price::Prices;
use crate::settings::{Platform, Setting, Settings};
use crate::turn::Turn;
use json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Key,
    Browser,
    Code,
    Local,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub id: &'static str,
    pub name: &'static str,
    pub label: &'static str,
    pub access: Access,
    pub rank: u32,
    pub window: u64,
    pub framing: Framing,
    pub owns: Vec<&'static str>,
    pub serves_all: bool,
    pub aliases: Vec<(&'static str, &'static str)>,
    pub tier_models: Vec<(&'static str, &'static str)>,
    pub prices: Prices,
    pub price_prefixes: Vec<&'static str>,
    pub price_date: &'static str,
    pub later_discount: Option<f64>,
    pub search_price: Option<f64>,
}

pub struct Ctx<'a> {
    pub settings: &'a Settings,
    pub platform: &'a Platform,
    pub http: &'a dyn Http,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
    pub browser: &'a dyn Browser,
    pub callback: &'a dyn Callback,
    pub process: &'a dyn Process,
    pub install: &'a dyn Installer,
}

pub struct EncodeInput<'a> {
    pub turn: &'a Turn,
    pub model: Option<&'a Model>,
    pub config: &'a Config,
    pub base: &'a str,
}

#[derive(Debug)]
pub struct Request {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
    pub state: State,
    pub framing: Framing,
}

pub struct Refused<'a> {
    pub status: u16,
    pub headers: &'a [(String, String)],
    pub body: &'a str,
}

pub struct TokenAnswer<'a> {
    pub status: u16,
    pub body: &'a str,
    pub previous: Option<&'a Tokens>,
    pub now_ms: i64,
}

pub struct Form {
    pub url: String,
    pub content_type: &'static str,
    pub body: String,
}

pub trait Provider {
    fn info(&self) -> Info;

    fn settings(&self) -> &'static [Setting];

    fn check(&self, _config: &Config) -> Result<(), String> {
        Ok(())
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String;

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)>;

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, String>;

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String>;

    fn classify(&self, refused: &Refused) -> Refusal;

    fn retries_after_refresh(&self, _status: u16) -> bool {
        false
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Option<Call>;

    fn page(&self, ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String>;

    fn finish(&self, _ctx: &Ctx, _config: &Config, models: Vec<Model>) -> Vec<Model> {
        models
    }

    fn limits(&self, _ctx: &Ctx, _config: &Config) -> Option<Call> {
        None
    }

    fn windows(&self, _ctx: &Ctx, _value: &Value, _language: &str) -> Result<Plan, String> {
        Err("this provider does not report plan limits".to_string())
    }

    fn search(&self, _ctx: &Ctx, _config: &Config, _query: &str) -> Option<Call> {
        None
    }

    fn hits(&self, _value: &Value) -> Result<Vec<Hit>, String> {
        Err("this provider has no web search of its own".to_string())
    }

    fn account_key(&self, _config: &Config) -> Option<String> {
        None
    }

    fn account_name(&self, shown: &str) -> String {
        shown.to_string()
    }

    fn refresh(&self, _ctx: &Ctx, _previous: &Tokens) -> Option<Form> {
        None
    }

    fn tokens(&self, _ctx: &Ctx, _answer: &TokenAnswer) -> Result<Tokens, String> {
        Err("this provider keeps no tokens; use an API key".to_string())
    }

    fn sign_in(&self, _ctx: &Ctx) -> Result<Config, String> {
        Err("this provider connects with an API key; there is no sign-in".to_string())
    }

    fn sign_in_with(&self, ctx: &Ctx, _fields: &[(String, String)]) -> Result<Config, String> {
        self.sign_in(ctx)
    }

    fn listed(&self, _ctx: &Ctx) -> Option<Result<Value, String>> {
        None
    }

    fn tier_model(&self, _weight: &str, _models: &[Model]) -> Option<String> {
        None
    }

    fn locals(&self, _ctx: &Ctx) -> Result<Vec<Local>, String> {
        Ok(Vec::new())
    }

    fn remove_local(&self, _ctx: &Ctx, _key: &str) -> Result<(), String> {
        Err("this provider keeps no models on this machine".to_string())
    }

    fn resume_local(&self, _ctx: &Ctx, _key: &str, _config: &Config) -> Result<(), String> {
        Err("this provider keeps no models on this machine".to_string())
    }

    fn warm(&self, _ctx: &Ctx, _model: &str) -> Result<(), String> {
        Ok(())
    }
}
