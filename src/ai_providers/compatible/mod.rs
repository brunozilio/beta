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
    vec![bearer(config.api_key.trim())]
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
        if config.keyed() {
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
mod tests {
    use super::Compatible;
    use crate::ai_providers::support::host::{Env, FakeHost, keyed};
    use sdk::{Access, Config, Provider};

    #[test]
    fn it_connects_only_with_an_api_key() {
        assert_eq!(Compatible.info().access, Access::Key);
        assert!(Compatible.check(&keyed("sk-1")).is_ok());
        let error = Compatible
            .check(&Config::default())
            .err()
            .unwrap_or_default();
        assert!(error.contains("/connect compatible key"), "{error}");
    }

    #[test]
    fn the_models_are_listed_from_the_configured_address_with_the_key() {
        let env = Env::new(Compatible.settings(), FakeHost::default());
        let call = Compatible.catalog(&env.ctx(), &keyed("sk-1"), "");
        let call = call.unwrap_or_else(|| panic!("no catalog call"));
        assert_eq!(call.url, "https://api.openai.com/v1/models");
        assert!(
            call.headers
                .contains(&("authorization".to_string(), "Bearer sk-1".to_string()))
        );
    }
}
