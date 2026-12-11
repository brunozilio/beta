mod account;
mod auth;
mod catalog;
mod encode;
mod frames;

use crate::ai_providers::prices::anthropic::{ANTHROPIC_PRICE_DATE, anthropic};
use crate::ai_providers::support::defaults;
use crate::ai_providers::support::{get, refreshable};
use crate::ai_providers::wires::{classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Model, Page, PlanLimits,
    Pricing, Provider, Refusal, Refused, Request, Routing, Session, Setting, State,
};

pub const ID: &str = "claude";

pub struct Claude;

impl Provider for Claude {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Claude Subscription",
            label: "Claude",
            access: Access::Browser,
            rank: 20,
            window: 200_000,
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

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        encode::headers(ctx, config)
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(
            &encode::ClaudeHooks { ctx },
            input,
            ctx.random,
        )?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(frames::refused, refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Option<Call> {
        let headers = self.headers(ctx, config);
        Some(get(
            config,
            ctx.settings.get("api"),
            headers,
            "/models?limit=1000",
        ))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(value)
    }

    fn finish(&self, ctx: &Ctx, _config: &Config, models: Vec<Model>) -> Vec<Model> {
        catalog::finish(ctx, models)
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        auth::sign_in(ctx)
    }

    fn routing(&self) -> Routing {
        Routing {
            owns: vec!["claude-"],
            serves_all: false,
            aliases: vec![
                ("sonnet", "claude-sonnet-5-5"),
                ("opus", "claude-opus-5-5"),
                ("haiku", "claude-haiku-5-5"),
            ],
            tier_models: vec![
                ("main", "claude-opus-5-5"),
                ("plan", "claude-opus-5-5"),
                ("execute", "claude-sonnet-5-5"),
                ("explore", "claude-haiku-5-5"),
                ("small", "claude-haiku-5-5"),
                ("background", "claude-haiku-5-5"),
            ],
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: anthropic(),
            prefixes: Vec::new(),
            date: ANTHROPIC_PRICE_DATE,
            later_discount: Some(0.5),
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
    use super::Claude;
    use crate::ai_providers::claude::testing::env;
    use crate::ai_providers::support::host::{keyed, subscription};
    use sdk::settings::TOKEN_VARIABLE;
    use sdk::{Config, Provider, Tokens};

    #[test]
    fn it_needs_both_tokens() {
        let only_access = Config {
            auth: Some(Tokens {
                access_token: "a".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        assert!(Claude.check(&only_access).is_err());
        assert!(Claude.check(&subscription()).is_ok());
        assert!(Claude.check(&keyed("sk-ant-api03-1")).is_ok());
    }

    #[test]
    fn a_token_lent_by_the_claude_code_variable_is_sent_like_a_stored_sign_in() {
        let env = env();
        assert_eq!(env.settings.get(TOKEN_VARIABLE), "CLAUDE_CODE_OAUTH_TOKEN");
        let lent = Config {
            auth: Some(Tokens {
                access_token: "sk-ant-oat01-lent".to_string(),
                ..Tokens::default()
            }),
            ..Config::default()
        };
        let mut stored = subscription();
        if let Some(auth) = stored.auth.as_mut() {
            auth.access_token = "sk-ant-oat01-lent".to_string();
        }
        let ctx = env.ctx();
        assert_eq!(Claude.headers(&ctx, &lent), Claude.headers(&ctx, &stored));
        assert!(Claude.headers(&ctx, &lent).contains(&(
            "authorization".to_string(),
            "Bearer sk-ant-oat01-lent".to_string()
        )));
    }
}
