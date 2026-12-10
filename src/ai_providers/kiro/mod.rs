mod account;
mod auth;
mod catalog;
mod encode;
mod search;

use crate::ai_providers::prices::bedrock::bedrock;
use crate::ai_providers::prices::openai::openai;
use crate::ai_providers::prices::{PRICE_DATE, merge};
use crate::ai_providers::support::defaults;
use crate::ai_providers::support::refreshable;
use crate::ai_providers::wires::event_stream;
use crate::ai_providers::wires::{classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Account, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Page, PlanLimits,
    Pricing, Provider, Refusal, Refused, Request, Routing, Session, Setting, State, WebSearch,
};

pub const ID: &str = "kiro";
const CHAT: &str = "AmazonCodeWhispererStreamingService.GenerateAssistantResponse";
pub(crate) const PROFILES: &str = "AmazonCodeWhispererService.ListAvailableProfiles";

pub struct Kiro;

impl Provider for Kiro {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Kiro Subscription",
            label: "Kiro",
            access: Access::Browser,
            rank: 70,
            window: 200_000,
            framing: Framing::Binary,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        defaults::of(ID)
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        if refreshable(config)?.account_id.is_empty() {
            return Err("Kiro profile ARN is missing; sign in again".to_string());
        }
        Ok(())
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        encode::runtime(ctx, config.account())
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        encode::signed(ctx, config.access_token(), CHAT)
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(&encode::KiroHooks { ctx }, input, ctx.random)?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(event_stream::classify, refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Option<Call> {
        Some(catalog::call(ctx, config, after))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(value).ok_or_else(|| "model catalog has no model array".to_string())
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        let mut auth = auth::sign_in(ctx)?;
        let (email, subject) = account::person(ctx, &auth);
        auth.email = email;
        auth.subject = subject;
        Ok(Config {
            auth: Some(auth),
            ..Config::default()
        })
    }

    fn routing(&self) -> Routing {
        Routing {
            owns: Vec::new(),
            serves_all: false,
            aliases: Vec::new(),
            tier_models: vec![
                ("main", "claude-opus-5.5"),
                ("plan", "claude-opus-5.5"),
                ("execute", "claude-sonnet-5.5"),
                ("explore", "claude-haiku-4.5"),
                ("small", "claude-haiku-4.5"),
                ("background", "claude-haiku-4.5"),
            ],
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: merge(vec![bedrock(), openai()]),
            prefixes: vec!["global.", "us.", "eu.", "apac.", "anthropic.", "openai."],
            date: PRICE_DATE,
            later_discount: None,
            search_price: None,
        }
    }

    fn session(&self) -> Option<&dyn Session> {
        Some(self)
    }

    fn plan_limits(&self) -> Option<&dyn PlanLimits> {
        Some(self)
    }

    fn web_search(&self) -> Option<&dyn WebSearch> {
        Some(self)
    }

    fn account(&self) -> Option<&dyn Account> {
        Some(self)
    }
}

#[cfg(test)]
mod testing;
