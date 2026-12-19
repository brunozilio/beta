mod account;
mod auth;
mod catalog;
mod encode;
mod frames;

use crate::defaults;
use crate::prices::anthropic::anthropic;
use crate::prices::vertex::vertex;
use builtin::ai_providers::prices::openai::{openai, sol_promotion};
use builtin::ai_providers::prices::{always, dated, merge, short_writes};
use builtin::ai_providers::support::get;
use builtin::ai_providers::wires::{classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Page, PlanLimits, Pricing,
    Provider, Refusal, Refused, Request, Setting, State,
};

pub const ID: &str = "copilot";

pub struct Copilot;

pub const TIERS: [[&str; 3]; 5] = [
    [ID, "main", "claude-opus-5.5"],
    [ID, "plan", "claude-opus-5.5"],
    [ID, "execute", "claude-sonnet-5.5"],
    [ID, "explore", "gpt-6-luna"],
    [ID, "small", "gpt-6-luna"],
];

pub fn sign_in(ctx: &Ctx) -> Result<Config, String> {
    auth::sign_in(ctx)
}

impl Provider for Copilot {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "GitHub Copilot Subscription",
            label: "GitHub Copilot",
            access: Access::Code,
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

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Result<Option<Call>, String> {
        Ok(Some(get(
            config,
            ctx.settings.get("api"),
            self.headers(ctx, config),
            "/models",
        )))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(value)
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
        }
    }

    fn plan_limits(&self) -> Option<&dyn PlanLimits> {
        Some(self)
    }
}

#[cfg(test)]
mod testing;

#[cfg(test)]
mod tests;
