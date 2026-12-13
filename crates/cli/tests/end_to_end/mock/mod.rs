mod offline;
mod scenarios;
mod wire;

use json::Value;
use sdk::provider::Access;
use sdk::{
    Call, Config, Ctx, EncodeInput, Event, Frame, Framing, Info, Kind, Model, Page, Provider,
    Refusal, Refused, Request, Setting, State, Turn,
};
use std::sync::{Arc, Mutex};
use wire::{events, line, lines};

pub use offline::Offline;

pub const ID: &str = "mock";
pub const MODEL: &str = "mock:demo";
const SCHEME: &str = "mock://";

pub type Tape = Arc<Mutex<Vec<Turn>>>;

pub struct Mock {
    pub tape: Tape,
}

impl Provider for Mock {
    fn info(&self) -> Info {
        Info {
            id: ID,
            name: "Mock",
            label: "Mock model (scripted, no network)",
            access: Access::Key,
            rank: 99,
            window: 200_000,
            framing: Framing::Ndjson,
        }
    }

    fn settings(&self) -> &'static [Setting] {
        &[Setting {
            key: sdk::settings::MAX_OUTPUT_TOKENS,
            default: "1000",
        }]
    }

    fn base(&self, _ctx: &Ctx, _config: &Config) -> String {
        format!("{SCHEME}model")
    }

    fn headers(&self, _ctx: &Ctx, _config: &Config) -> Vec<(String, String)> {
        Vec::new()
    }

    fn encode(&self, _ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        self.tape.lock().unwrap().push(input.turn.clone());
        Ok(Request {
            url: format!("{}/turn", input.base),
            headers: Vec::new(),
            body: line("lines", Value::Array(lines(input.turn))),
            state: State::new(()),
            framing: Framing::Ndjson,
        })
    }

    fn frame(
        &self,
        _state: &mut State,
        frames: &[Frame],
        _end: bool,
    ) -> Result<Vec<Event>, String> {
        Ok(frames.iter().flat_map(events).collect())
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        Refusal::new(
            Kind::Provider,
            format!("the mock model answered {}", refused.status),
        )
    }

    fn catalog(&self, _ctx: &Ctx, _config: &Config, _after: &str) -> Option<Call> {
        Some(Call {
            url: format!("{SCHEME}model/models"),
            headers: Vec::new(),
            body: None,
        })
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, _value: &Value) -> Result<Page, String> {
        Ok(Page {
            models: vec![Model::new(ID, "demo", "Mock demo")],
            next: None,
        })
    }
}
