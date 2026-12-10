mod account;
mod auth;
mod catalog;
mod encode;

use crate::prices::vertex::{VERTEX_PRICE_DATE, vertex, vertex_partners};
use crate::prices::{merge, with_suffixes};
use crate::support::defaults;
use crate::support::refreshable;
use crate::wires::cloud_code::{self};
use crate::wires::{classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Model, Page, PlanLimits,
    Pricing, Provider, Refusal, Refused, Request, Routing, Session, Setting, State,
};

pub const ID: &str = "antigravity";

const TIERS: [&str; 4] = ["minimal", "low", "medium", "high"];

pub struct Antigravity;

fn text_of(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

impl Provider for Antigravity {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Antigravity Subscription",
            label: "Antigravity",
            access: Access::Browser,
            rank: 80,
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

    fn catalog(&self, ctx: &Ctx, config: &Config, after: &str) -> Option<Call> {
        Some(catalog::call(ctx, config, after))
    }

    fn page(&self, _ctx: &Ctx, config: &Config, value: &Value) -> Result<Page, String> {
        catalog::page(config, value)
    }

    fn finish(&self, ctx: &Ctx, config: &Config, models: Vec<Model>) -> Vec<Model> {
        catalog::finish(ctx, config, models)
    }

    fn sign_in(&self, ctx: &Ctx) -> Result<Config, String> {
        auth::sign_in(ctx)
    }

    fn routing(&self) -> Routing {
        Routing {
            owns: Vec::new(),
            serves_all: true,
            aliases: Vec::new(),
            tier_models: vec![
                ("main", "gemini-4-argon-high"),
                ("plan", "gemini-4-argon-high"),
                ("explore", "gemini-3.8-flash-low"),
                ("small", "gemini-3.8-flash-low"),
            ],
        }
    }

    fn pricing(&self) -> Pricing {
        Pricing {
            prices: with_suffixes(merge(vec![vertex(), vertex_partners()]), &TIERS),
            prefixes: Vec::new(),
            date: VERTEX_PRICE_DATE,
            later_discount: None,
            search_price: None,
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
    use super::Antigravity;
    use super::testing::signed_in;
    use sdk::Provider;

    #[test]
    fn a_credential_without_a_project_asks_for_a_new_sign_in() {
        let mut without = signed_in();
        if let Some(auth) = without.auth.as_mut() {
            auth.account_id.clear();
        }
        assert!(
            Antigravity
                .check(&without)
                .is_err_and(|e| e.contains("project"))
        );
    }
}
