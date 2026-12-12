use crate::event::{Event, Frame, Framing, Refusal, State, Usage};
use crate::model::{Call, Config, Hit, Model, Page, Plan, Tokens};
use crate::ports::{Browser, Callback, Clock, Http, Random};
use crate::price::Prices;
use crate::settings::{Platform, Setting, Settings};
use crate::turn::Turn;
use json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Key,
    Browser,
    Code,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub id: &'static str,
    pub name: &'static str,
    pub label: &'static str,
    pub access: Access,
    pub rank: u32,
    pub window: u64,
    pub framing: Framing,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Routing {
    pub owns: Vec<&'static str>,
    pub serves_all: bool,
    pub aliases: Vec<(&'static str, &'static str)>,
    pub tier_models: Vec<(&'static str, &'static str)>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pricing {
    pub prices: Prices,
    pub prefixes: Vec<&'static str>,
    pub date: &'static str,
    pub later_discount: Option<f64>,
    pub search_price: Option<f64>,
}

impl Pricing {
    pub fn cost(&self, model: &str, day: &str, usage: &Usage) -> Option<f64> {
        let mut bare = model;
        let prefixes = self.prefixes.iter().filter(|prefix| !prefix.is_empty());
        while let Some(rest) = prefixes
            .clone()
            .find_map(|prefix| bare.strip_prefix(prefix))
        {
            bare = rest;
        }
        self.prices.on(bare, day).map(|price| price.cost(usage))
    }
}

pub struct Ctx<'a> {
    pub settings: &'a Settings,
    pub platform: &'a Platform,
    pub http: &'a dyn Http,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
    pub browser: &'a dyn Browser,
    pub callback: &'a dyn Callback,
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
    pub headers: Vec<(String, String)>,
}

pub trait Provider: Send + Sync {
    fn info(&self) -> Info;

    fn settings(&self) -> &'static [Setting];

    fn base(&self, ctx: &Ctx, config: &Config) -> String;

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)>;

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal>;

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String>;

    fn classify(&self, refused: &Refused) -> Refusal;

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Option<Call>;

    fn page(&self, ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String>;

    fn check(&self, _config: &Config) -> Result<(), String> {
        Ok(())
    }

    fn finish(&self, _ctx: &Ctx, _config: &Config, models: Vec<Model>) -> Vec<Model> {
        models
    }

    fn sign_in(&self, _ctx: &Ctx) -> Result<Config, String> {
        Err("this provider connects with an API key; there is no sign-in".to_string())
    }

    fn routing(&self) -> Routing {
        Routing::default()
    }

    fn pricing(&self) -> Pricing {
        Pricing::default()
    }

    fn session(&self) -> Option<&dyn Session> {
        None
    }

    fn plan_limits(&self) -> Option<&dyn PlanLimits> {
        None
    }

    fn web_search(&self) -> Option<&dyn WebSearch> {
        None
    }

    fn account(&self) -> Option<&dyn Account> {
        None
    }
}

pub trait Session {
    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form>;

    fn tokens(&self, ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String>;

    fn retries_after_refresh(&self, _status: u16) -> bool {
        false
    }
}

pub trait PlanLimits {
    fn limits(&self, ctx: &Ctx, config: &Config) -> Option<Call>;

    fn windows(&self, ctx: &Ctx, value: &Value, language: &str) -> Result<Plan, String>;
}

pub trait WebSearch {
    fn search(&self, ctx: &Ctx, config: &Config, query: &str) -> Option<Call>;

    fn hits(&self, value: &Value) -> Result<Vec<Hit>, String>;
}

pub trait Account {
    fn account_key(&self, config: &Config) -> Option<String>;

    fn account_name(&self, shown: &str) -> String;
}

#[cfg(test)]
mod tests;
