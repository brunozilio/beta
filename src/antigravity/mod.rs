mod account;
mod auth;
mod catalog;
mod encode;

use crate::defaults;
use crate::prices::vertex::{vertex, vertex_partners};
use builtin::ai_providers::prices::{merge, with_suffixes};
use builtin::ai_providers::support::refreshable;
use builtin::ai_providers::wires::cloud_code::{self};
use builtin::ai_providers::wires::{classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Model, Page, PlanLimits,
    Pricing, Provider, Refusal, Refused, Request, Session, Setting, State,
};

pub const ID: &str = "antigravity";

const LEVELS: [&str; 4] = ["minimal", "low", "medium", "high"];

pub const TIERS: [[&str; 3]; 4] = [
    [ID, "main", "gemini-4-argon-high"],
    [ID, "plan", "gemini-4-argon-high"],
    [ID, "explore", "gemini-3.8-flash-low"],
    [ID, "small", "gemini-3.8-flash-low"],
];

pub use auth::sign_in;

pub struct Antigravity;

impl Provider for Antigravity {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Antigravity Subscription",
            label: "Antigravity",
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
        if refreshable(config)?.account_id.is_empty() {
            return Err("the Antigravity project is missing; sign in again".to_string());
        }
        Ok(())
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        let key = if config.keyed() { "gemini_api" } else { "api" };
        ctx.settings.get(key).to_string()
    }

    fn headers(&self, ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        if config.keyed() {
            encode::key_headers(config)
        } else {
            encode::signed(ctx, config.access_token())
        }
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(
            &encode::AntigravityHooks { ctx },
            input,
            ctx.random,
        )?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(cloud_code::classify, refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Result<Option<Call>, String> {
        Ok(Some(catalog::call(ctx, config, after)))
    }

    fn page(&self, _ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(config, value)
    }

    fn finish(&self, ctx: &Ctx, config: &Config, models: Vec<Model>) -> Result<Vec<Model>, String> {
        Ok(catalog::finish(ctx, config, models))
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: with_suffixes(merge(vec![vertex(), vertex_partners()]), &LEVELS),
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
