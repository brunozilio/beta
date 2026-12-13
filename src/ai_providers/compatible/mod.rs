mod catalog;
mod encode;

use crate::ai_providers::support::defaults;
use crate::ai_providers::support::{bearer, get, root, with_accept_json};
use crate::ai_providers::wires::{chat, classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Page, Provider, Refusal,
    Refused, Request, Setting, State,
};

pub const ID: &str = "compatible";

pub struct Compatible;

fn api<'a>(ctx: &'a Ctx) -> &'a str {
    ctx.settings.get("api").trim_end_matches('/')
}

fn headers(config: &Config) -> Vec<(String, String)> {
    match config.api_key.trim() {
        "" => Vec::new(),
        key => vec![bearer(key)],
    }
}

impl Provider for Compatible {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "OpenAI-compatible API",
            label: "OpenAI-compatible API",
            access: Access::Key,
            rank: 90,
            window: 128_000,
            framing: Framing::Sse,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        defaults::of(ID)
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        if config.keyed() || !config.base_url.trim().is_empty() {
            Ok(())
        } else {
            Err(format!(
                "this provider needs an API key; use /connect {ID} key"
            ))
        }
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        root(config, api(ctx))
    }

    fn headers(&self, _ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        headers(config)
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(&encode::ChatHooks, input, ctx.random)?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(chat::classify, refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Option<Call> {
        let sent = with_accept_json(headers(config));
        Some(get(config, api(ctx), sent, "/models"))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(value)
    }
}

#[cfg(test)]
mod tests;
