mod account;
mod auth;
mod catalog;
mod defaults;
mod described;
mod encode;
mod frames;
pub mod prices;

use crate::claude::prices::anthropic::anthropic;
use crate::support::{get, refreshable};
use crate::wires::{classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Model, Page, PlanLimits,
    Pricing, Provider, Refusal, Refused, Request, Session, Setting, State,
};

pub const ID: &str = "claude";

pub struct Claude;

pub const TIERS: [[&str; 3]; 6] = [
    [ID, "main", "claude-opus-5-5"],
    [ID, "plan", "claude-opus-5-5"],
    [ID, "execute", "claude-sonnet-5-5"],
    [ID, "explore", "claude-haiku-5-5"],
    [ID, "small", "claude-haiku-5-5"],
    [ID, "background", "claude-haiku-5-5"],
];

pub fn sign_in(ctx: &Ctx) -> Result<Config, String> {
    auth::sign_in(ctx)
}

impl Provider for Claude {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Claude Subscription",
            label: "Claude",
            access: Access::Browser,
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

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Result<Option<Call>, String> {
        let headers = self.headers(ctx, config);
        Ok(Some(get(
            config,
            ctx.settings.get("api"),
            headers,
            "/models?limit=1000",
        )))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(value)
    }

    fn finish(
        &self,
        ctx: &Ctx,
        _config: &Config,
        models: Vec<Model>,
    ) -> Result<Vec<Model>, String> {
        Ok(catalog::finish(ctx, models))
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: anthropic(),
            prefixes: Vec::new(),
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
mod tests;
