mod account;
mod auth;
mod catalog;
mod encode;

use crate::defaults;
use crate::prices::xai::xai;
use builtin::ai_providers::support::{bearer, get, pair, refreshable};
use builtin::ai_providers::wires::responses::{self};
use builtin::ai_providers::wires::{classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Model, Page, PlanLimits,
    Pricing, Provider, Refusal, Refused, Request, Session, Setting, State,
};

pub const ID: &str = "grok";

pub struct Grok;

pub use auth::sign_in;

pub const TIERS: [[&str; 3]; 4] = [
    [ID, "main", "grok-4.7"],
    [ID, "plan", "grok-4.7"],
    [ID, "explore", "grok-4.20-0309-non-reasoning"],
    [ID, "small", "grok-4.20-0309-non-reasoning"],
];

impl Provider for Grok {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Grok Subscription",
            label: "Grok",
            access: Access::Code,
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

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Result<Option<Call>, String> {
        let headers = self.headers(ctx, config);
        Ok(Some(get(
            config,
            ctx.settings.get("api"),
            headers,
            "/models",
        )))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(value)
    }

    fn finish(
        &self,
        _ctx: &Ctx,
        _config: &Config,
        mut models: Vec<Model>,
    ) -> Result<Vec<Model>, String> {
        models.sort_by(|a, b| b.id.cmp(&a.id));
        Ok(models)
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: xai(),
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
