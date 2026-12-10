mod account;
mod auth;
mod catalog;
mod encode;

use crate::ai_providers::prices::openai::{OPENAI_PRICE_DATE, openai};
use crate::ai_providers::support::defaults;
use crate::ai_providers::support::{get, refreshable, with_accept_json};
use crate::ai_providers::wires::responses::{self};
use crate::ai_providers::wires::{classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Page, PlanLimits, Pricing,
    Provider, Refusal, Refused, Request, Routing, Session, Setting, State,
};

pub const ID: &str = "openai";

pub struct Chatgpt;

impl Provider for Chatgpt {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "ChatGPT Subscription",
            label: "ChatGPT",
            access: Access::Browser,
            rank: 40,
            window: 400_000,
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
        if refreshable(config)?.account_id.is_empty() {
            return Err("ChatGPT account_id is missing; sign in again".to_string());
        }
        Ok(())
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        if config.keyed() {
            ctx.settings.get("platform_api").to_string()
        } else {
            format!("{}/codex", ctx.settings.get("api"))
        }
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        encode::headers(ctx, config)
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(
            &encode::ChatgptHooks { ctx },
            input,
            ctx.random,
        )?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(responses::classify, refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Option<Call> {
        let headers = self.headers(ctx, config);
        let settings = ctx.settings;
        if config.keyed() {
            return Some(get(
                config,
                settings.get("platform_api"),
                with_accept_json(headers),
                "/models",
            ));
        }
        let path = format!("/codex/models?client_version={}", settings.get("version"));
        Some(get(config, settings.get("api"), headers, &path))
    }

    fn page(&self, _ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(config, value)
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        auth::sign_in(ctx)
    }

    fn routing(&self) -> Routing {
        Routing {
            owns: vec!["gpt-", "o1", "o3", "o4"],
            serves_all: false,
            aliases: Vec::new(),
            tier_models: vec![
                ("main", "gpt-6.2-astra"),
                ("plan", "gpt-6.2-astra"),
                ("explore", "gpt-6-luna"),
                ("small", "gpt-6-luna"),
                ("background", "gpt-6-luna"),
            ],
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: openai(),
            prefixes: Vec::new(),
            date: OPENAI_PRICE_DATE,
            later_discount: None,
            search_price: Some(0.01),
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
    use super::Chatgpt;
    use crate::ai_providers::support::host::{keyed, subscription};
    use sdk::{Config, Provider, Tokens};

    #[test]
    fn the_account_id_is_required() {
        let without = Config {
            auth: Some(Tokens {
                access_token: "a".to_string(),
                refresh_token: "r".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert!(Chatgpt.check(&without).is_err());
        assert!(Chatgpt.check(&subscription()).is_ok());
        assert!(Chatgpt.check(&keyed("sk-proj-1")).is_ok());
    }
}
