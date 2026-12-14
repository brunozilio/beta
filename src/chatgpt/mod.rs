mod account;
mod auth;
mod catalog;
mod encode;

use crate::defaults;
use builtin::ai_providers::prices::openai::openai;
use builtin::ai_providers::support::{get, refreshable, with_accept_json};
use builtin::ai_providers::wires::responses::{self};
use builtin::ai_providers::wires::{classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Page, PlanLimits, Pricing,
    Provider, Refusal, Refused, Request, Session, Setting, State,
};

pub const ID: &str = "openai";

pub struct Chatgpt;

pub const TIERS: [[&str; 3]; 5] = [
    [ID, "main", "gpt-6.2-astra"],
    [ID, "plan", "gpt-6.2-astra"],
    [ID, "explore", "gpt-6-luna"],
    [ID, "small", "gpt-6-luna"],
    [ID, "background", "gpt-6-luna"],
];

pub fn sign_in(ctx: &Ctx) -> Result<Config, String> {
    auth::sign_in(ctx)
}

impl Provider for Chatgpt {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "ChatGPT Subscription",
            label: "ChatGPT",
            access: Access::Browser,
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

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Result<Option<Call>, String> {
        let headers = self.headers(ctx, config);
        let settings = ctx.settings;
        if config.keyed() {
            return Ok(Some(get(
                config,
                settings.get("platform_api"),
                with_accept_json(headers),
                "/models",
            )));
        }
        let path = format!("/codex/models?client_version={}", settings.get("version"));
        Ok(Some(get(config, settings.get("api"), headers, &path)))
    }

    fn page(&self, _ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(config, value)
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: openai(),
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
