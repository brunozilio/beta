mod account;
mod auth;
mod catalog;
mod encode;

use crate::ai_providers::prices::xai::{XAI_PRICE_DATE, XAI_SEARCH_PRICE, xai};
use crate::ai_providers::support::defaults;
use crate::ai_providers::support::{bearer, get, pair, refreshable};
use crate::ai_providers::wires::responses::{self};
use crate::ai_providers::wires::{classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Model, Page, PlanLimits,
    Pricing, Provider, Refusal, Refused, Request, Routing, Session, Setting, State,
};

pub const ID: &str = "grok";

pub struct Grok;

impl Provider for Grok {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Grok Subscription",
            label: "Grok",
            access: Access::Code,
            rank: 60,
            window: 500_000,
            framing: Framing::Sse,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        defaults::of(ID)
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        if config.keyed() {
            return Ok(());
        }
        refreshable(config).map(|_| ())
    }

    fn base(&self, ctx: &Ctx, _config: &Config) -> String {
        ctx.settings.get("api").to_string()
    }

    fn headers(&self, _ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        let mut sent = vec![pair("accept", "text/event-stream")];
        if config.keyed() {
            sent.push(bearer(config.api_key.trim()));
        } else if config.auth.is_some() {
            sent.push(bearer(config.access_token()));
        }
        sent
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(&encode::GrokHooks { ctx }, input, ctx.random)?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(responses::classify, refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Option<Call> {
        let headers = self.headers(ctx, config);
        Some(get(config, ctx.settings.get("api"), headers, "/models"))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(value)
    }

    fn finish(&self, _ctx: &Ctx, _config: &Config, mut models: Vec<Model>) -> Vec<Model> {
        models.sort_by(|a, b| b.id.cmp(&a.id));
        models
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        auth::sign_in(ctx)
    }

    fn routing(&self) -> Routing {
        Routing {
            owns: vec!["grok"],
            serves_all: false,
            aliases: Vec::new(),
            tier_models: vec![
                ("main", "grok-4.7"),
                ("plan", "grok-4.7"),
                ("explore", "grok-4.20-0309-non-reasoning"),
                ("small", "grok-4.20-0309-non-reasoning"),
            ],
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: xai(),
            prefixes: Vec::new(),
            date: XAI_PRICE_DATE,
            later_discount: None,
            search_price: Some(XAI_SEARCH_PRICE),
        }
    }

    fn session(&self) -> Option<&dyn Session> {
        Some(self)
    }

    fn plan_limits(&self) -> Option<&dyn PlanLimits> {
        Some(self)
    }
}

#[cfg(test)]
mod testing;

#[cfg(test)]
mod tests {
    use super::Grok;
    use super::testing::signed_in;
    use crate::ai_providers::support::host::keyed;
    use sdk::{Config, Provider, Tokens};

    #[test]
    fn the_subscription_needs_both_tokens_and_a_key_is_enough() {
        let only_access = Config {
            auth: Some(Tokens {
                access_token: "a".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert!(Grok.check(&signed_in()).is_ok());
        assert!(Grok.check(&only_access).is_err());
        assert!(Grok.check(&keyed("xai-1")).is_ok());
    }
}
