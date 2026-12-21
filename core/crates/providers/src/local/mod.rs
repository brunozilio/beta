use crate::compatible::Compatible;
use crate::support::defaults::{Table, all, among};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Page, Provider, Refusal,
    Refused, Request, Setting, State,
};
use std::sync::OnceLock;

pub const ID: &str = "local";
pub const MODEL: &str = "qwen4-35b-a3b";
pub const PORT: u16 = 47_811;
pub const WINDOW: u64 = 131_072;
pub const TIERS: [[&str; 3]; 4] = [
    [ID, "main", MODEL],
    [ID, "plan", MODEL],
    [ID, "explore", MODEL],
    [ID, "small", MODEL],
];

const SOURCES: &[&str] = &[include_str!("config.toml")];

pub struct Local;

pub fn sign_in(_ctx: &Ctx) -> Result<Config, String> {
    Ok(Config::default())
}

impl Provider for Local {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "This Mac",
            label: "This Mac (local model)",
            access: Access::Code,
            window: WINDOW,
            framing: Framing::Sse,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        static TABLES: OnceLock<Vec<Table>> = OnceLock::new();
        among(TABLES.get_or_init(|| all(SOURCES).unwrap_or_default()), ID)
    }

    fn check(&self, _config: &Config) -> Result<(), String> {
        Ok(())
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        Compatible.base(ctx, config)
    }

    fn headers(&self, _ctx: &Ctx, _config: &Config) -> Vec<(String, String)> {
        Vec::new()
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Compatible.encode(ctx, input)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        Compatible.frame(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        Compatible.classify(refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Result<Option<Call>, String> {
        Compatible.catalog(ctx, config, after)
    }

    fn page(&self, ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String> {
        Compatible.page(ctx, config, value)
    }
}

#[cfg(test)]
mod tests;
