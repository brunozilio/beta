use builtin::ai_providers::support::{bearer, get, items, root, with_accept_json};
use builtin::ai_providers::wires::{Hooks, Wire, chat, classify_with, encode_with, frame_with};
use json::Value;
use sdk::{
    Access, Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Model, Page, Provider,
    Refusal, Refused, Request, Setting, State,
};

pub const ID: &str = "gateway";

const SETTINGS: &[Setting] = &[
    Setting {
        key: sdk::settings::MAX_OUTPUT_TOKENS,
        default: "1000",
    },
    Setting {
        key: "api",
        default: "https://gateway.test/v1",
    },
    Setting {
        key: builtin::signin::KEY_VARIABLE,
        default: "GATEWAY_API_KEY",
    },
    Setting {
        key: builtin::signin::ADDRESS_VARIABLE,
        default: "GATEWAY_BASE_URL",
    },
    Setting {
        key: "addresses",
        default: "Local http://localhost:11434/v1",
    },
];

pub struct Gateway;

struct ChatHooks;

fn headers(config: &Config) -> Vec<(String, String)> {
    match config.api_key.trim() {
        "" => Vec::new(),
        key => vec![bearer(key)],
    }
}

impl Hooks for ChatHooks {
    fn wire(&self, _model: Option<&Model>) -> Wire {
        Wire::Chat
    }

    fn path(&self, _config: &Config, _model: Option<&Model>, _body: &Value) -> String {
        "/chat/completions".to_string()
    }

    fn headers(&self, config: &Config) -> Vec<(String, String)> {
        headers(config)
    }
}

impl Provider for Gateway {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Gateway",
            label: "Gateway (a keyed Chat Completions server, for tests)",
            access: Access::Key,
            window: 128_000,
            framing: Framing::Sse,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    fn base(&self, ctx: &Ctx, config: &Config) -> String {
        root(config, ctx.settings.get("api"))
    }

    fn headers(&self, _ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        headers(config)
    }

    fn encode(&self, ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(encode_with(&ChatHooks, input, ctx.random)?)
    }

    fn frame(&self, state: &mut State, frames: &[Frame], end: bool) -> Result<Vec<Event>, String> {
        frame_with(state, frames, end)
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        classify_with(chat::classify, refused)
    }

    fn catalog(&self, ctx: &Ctx, config: &Config, _after: &str) -> Result<Option<Call>, String> {
        let sent = with_accept_json(headers(config));
        Ok(Some(get(config, ctx.settings.get("api"), sent, "/models")))
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, value: &Value) -> Result<Page, String> {
        let id = |item: &Value| item.get("id").and_then(Value::as_str).map(str::to_string);
        let models = items(value, "data")?
            .iter()
            .filter_map(id)
            .map(|id| Model::new(ID, &id, &id))
            .collect();
        Ok(Page { models, next: None })
    }
}
