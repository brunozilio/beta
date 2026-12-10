mod account;
mod auth;
mod catalog;
mod encode;
mod frames;

use crate::ai_providers::prices::anthropic::anthropic;
use crate::ai_providers::prices::openai::{openai, sol_promotion};
use crate::ai_providers::prices::vertex::vertex;
use crate::ai_providers::prices::{PRICE_DATE, always, dated, merge, short_writes};
use crate::ai_providers::support::defaults;
use crate::ai_providers::support::get;
use crate::ai_providers::wires::{classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Page, PlanLimits, Pricing,
    Provider, Refusal, Refused, Request, Routing, Setting, State,
};

pub const ID: &str = "copilot";

pub struct Copilot;

impl Provider for Copilot {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "GitHub Copilot Subscription",
            label: "GitHub Copilot",
            access: Access::Code,
            rank: 50,
            window: 131_072,
            framing: Framing::Sse,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        defaults::of(ID)
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        let token = config.access_token();
        if token.is_empty() || token.chars().any(char::is_whitespace) {
            return Err("GitHub token is empty or contains whitespace; paste it again".to_string());
        }
        if token.starts_with("ghp_") {
            return Err("classic personal access tokens (ghp_) do not work with Copilot; sign in, or use a fine-grained token with the Copilot Requests permission".to_string());
        }
        Ok(())
    }

    fn base(&self, ctx: &Ctx, _config: &Config) -> String {
        ctx.settings.get("api").to_string()
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        encode::headers(ctx, config)
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(
            &encode::CopilotHooks { ctx },
            input,
            ctx.random,
        )?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, answer: &Refused) -> Refusal {
        classify_with(frames::refused, answer)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Option<Call> {
        Some(get(
            config,
            ctx.settings.get("api"),
            self.headers(ctx, config),
            "/models",
        ))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(value)
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        auth::sign_in(ctx)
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
                ("explore", "gpt-6-luna"),
                ("small", "gpt-6-luna"),
            ],
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: merge(vec![
                openai(),
                sdk::price::Prices(vec![dated("gpt-5.6-sol", vec![always(sol_promotion())])]),
                short_writes(anthropic()),
                vertex(),
            ]),
            prefixes: Vec::new(),
            date: PRICE_DATE,
            later_discount: None,
            search_price: None,
        }
    }

    fn plan_limits(&self) -> Option<&dyn PlanLimits> {
        Some(self)
    }
}

#[cfg(test)]
mod testing;

#[cfg(test)]
mod tests {
    use super::Copilot;
    use sdk::{Config, Provider, Tokens};

    #[test]
    fn a_classic_token_is_refused_and_a_fine_grained_one_is_taken() {
        let token = |text: &str| Config {
            auth: Some(Tokens {
                access_token: text.to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert!(Copilot.check(&token("gho_abc")).is_ok());
        assert!(Copilot.check(&token("ghp_classic")).is_err());
        assert!(Copilot.check(&token("")).is_err());
        assert!(Copilot.check(&token("a b")).is_err());
    }
}
