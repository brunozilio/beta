use super::{Access, Ctx, EncodeInput, Info, Pricing, Provider, Refused, Request, Routing};
use crate::event::{Event, Frame, Framing, Kind, Refusal, State, Usage};
use crate::model::{Call, Config, Page};
use crate::price::{CacheWrite, Dated, Price, Prices, Rates};
use json::Value;

struct Echo;

impl Provider for Echo {
    fn info(&self) -> Info {
        Info {
            id: "echo",
            name: "Echo",
            label: "Echo",
            access: Access::Key,
            rank: 1,
            window: 8_000,
            framing: Framing::Sse,
        }
    }

    fn settings(&self) -> &'static [crate::Setting] {
        &[]
    }

    fn base(&self, _ctx: &Ctx, _config: &Config) -> String {
        "https://echo.example".to_string()
    }

    fn headers(&self, _ctx: &Ctx, config: &Config) -> Vec<(String, String)> {
        vec![("x-api-key".to_string(), config.api_key.clone())]
    }

    fn encode(&self, _ctx: &Ctx, input: &EncodeInput) -> Result<Request, Refusal> {
        Ok(Request {
            url: format!("{}/chat", input.base),
            headers: Vec::new(),
            body: Value::Null,
            state: State::new(()),
            framing: Framing::Sse,
        })
    }

    fn frame(&self, _: &mut State, frames: &[Frame], _: bool) -> Result<Vec<Event>, String> {
        Ok(frames
            .iter()
            .filter_map(|frame| match frame {
                Frame::Sse { data, .. } => Some(Event::Text(data.clone())),
                _ => None,
            })
            .collect())
    }

    fn classify(&self, refused: &Refused) -> Refusal {
        Refusal::new(Kind::Provider, refused.body)
    }

    fn catalog(&self, _ctx: &Ctx, _config: &Config, _after: &str) -> Option<Call> {
        None
    }

    fn page(&self, _ctx: &Ctx, _config: &Config, _value: &Value) -> Result<Page, String> {
        Ok(Page::default())
    }
}

#[test]
fn a_provider_needs_only_the_core_methods_and_has_no_extras_by_default() {
    let echo: &dyn Provider = &Echo;
    assert_eq!(echo.info().id, "echo");
    assert_eq!(echo.check(&Config::default()), Ok(()));
    assert_eq!(echo.routing(), Routing::default());
    assert_eq!(echo.pricing(), Pricing::default());
    assert!(echo.session().is_none());
    assert!(echo.plan_limits().is_none());
    assert!(echo.web_search().is_none());
    assert!(echo.account().is_none());
}

#[test]
fn a_plain_error_text_becomes_a_provider_refusal() {
    let refusal = Refusal::from("the model is missing".to_string());
    assert_eq!(refusal.kind, Kind::Provider);
    assert_eq!(refusal.to_string(), "the model is missing");
}

#[test]
fn a_call_is_priced_by_its_model_without_the_routing_prefixes() {
    let price = Price {
        rates: Rates {
            input: 2.0,
            output: 10.0,
            cache_read: 0.2,
            cache_write: CacheWrite::Flat(2.5),
        },
        tiers: Vec::new(),
        audio: None,
        search: None,
    };
    let dated = vec![Dated { from: None, price }];
    let pricing = Pricing {
        prices: Prices(vec![("claude-sonnet".to_string(), dated)]),
        prefixes: vec!["", "us.", "anthropic."],
        ..Pricing::default()
    };
    let usage = Usage {
        input: Some(500_000),
        output: Some(100_000),
        ..Usage::default()
    };
    let day = "2026-12-01";
    assert_eq!(
        pricing.cost("us.anthropic.claude-sonnet", day, &usage),
        Some(2.0)
    );
    assert_eq!(pricing.cost("claude-sonnet", day, &usage), Some(2.0));
    assert_eq!(pricing.cost("claude-other", day, &usage), None);
}
