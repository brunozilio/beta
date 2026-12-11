use super::{Wire, put, take};
use json::Value;
use sdk::price::{CacheWrite, Dated, Price, Prices, Rates, Search, SearchUnit, Tier};
use sdk::{
    Access, Block, Cache, CacheWrites, Call, Capabilities, Config, Event, Frame, Framing, Image,
    Info, Intent, Kind, Message, Modal, Model, Page, Plan, Platform, Pricing, Refusal, Role,
    Routing, Setting, Settings, StopReason, Tokens, ToolSpec, Turn, Usage, Window,
};
use std::fmt::Debug;

fn round<T: Wire + PartialEq + Debug>(value: T) {
    let text = put(&value).to_json();
    let back: T = take(&json::parse(&text).unwrap()).unwrap();
    assert_eq!(back, value, "{text}");
}

fn image() -> Image {
    Image {
        media_type: "image/png".into(),
        data: "aGk=".into(),
    }
}

#[test]
fn a_whole_turn_crosses_the_wire_unchanged() {
    let blocks = vec![
        Block::Text("hi\nthere".into()),
        Block::Reminder("remember".into()),
        Block::Image(image()),
        Block::ToolUse {
            id: "t1".into(),
            name: "bash".into(),
            input: json::parse(r#"{"command":"ls"}"#).unwrap(),
        },
        Block::ToolResult {
            id: "t1".into(),
            content: "ok".into(),
            is_error: false,
            images: Some(vec![image()]),
        },
        Block::Thinking {
            text: "hmm".into(),
            payload: Some("sig".into()),
            origin: None,
        },
        Block::Native {
            origin: "openai".into(),
            item: Value::Null,
        },
    ];
    round(Turn {
        model: "claude:opus".into(),
        system: "be brief".into(),
        messages: vec![
            Message {
                role: Role::User,
                blocks,
            },
            Message {
                role: Role::Assistant,
                blocks: Vec::new(),
            },
        ],
        tools: vec![ToolSpec {
            name: "bash".into(),
            description: "runs".into(),
            schema: json::parse(r#"{"type":"object"}"#).unwrap(),
        }],
        effort: "high".into(),
        max_tokens: 32_000,
        intent: Some(Intent {
            cache: Some(Cache::Long),
            key: None,
        }),
        conversation: "c1".into(),
    });
}

#[test]
fn every_event_crosses_the_wire_unchanged() {
    let usage = Usage {
        input: Some(10),
        output: None,
        cache_read: Some(1),
        cache_write: None,
        searches: None,
        cache_writes: Some(CacheWrites { short: 1, long: 2 }),
        modalities: vec![(
            "audio".into(),
            Modal {
                input: 1,
                output: 2,
                cache_read: 3,
            },
        )],
        credits: Some(0.5),
    };
    let refusal = Refusal {
        kind: Kind::Overloaded,
        message: "wait".into(),
        retry_after_ms: Some(1000),
    };
    for event in [
        Event::Text("a".into()),
        Event::Thinking("b".into()),
        Event::Seal {
            payload: None,
            origin: Some("x".into()),
        },
        Event::Break,
        Event::Block(Block::Text("c".into())),
        Event::ToolInput {
            name: "n".into(),
            piece: "{".into(),
        },
        Event::Searching {
            id: "s".into(),
            query: "q".into(),
        },
        Event::Searched {
            id: "s".into(),
            found: "f".into(),
        },
        Event::Usage(usage),
        Event::Stop(StopReason::PauseTurn),
        Event::Served("m".into()),
        Event::Error(refusal),
        Event::Done,
    ] {
        round(event);
    }
}

#[test]
fn frames_and_framings_cross_the_wire_unchanged() {
    round(Frame::Sse {
        event: "message".into(),
        data: "{}".into(),
    });
    round(Frame::Binary {
        headers: vec![(":event-type".into(), "chunk".into())],
        payload: "p".into(),
    });
    round(Frame::Json(json::parse("[1,2]").unwrap()));
    round(vec![Framing::Sse, Framing::Binary, Framing::Ndjson]);
}

#[test]
fn models_sign_ins_and_answers_cross_the_wire_unchanged() {
    round(Model {
        id: "p:m".into(),
        label: "M".into(),
        provider: "p".into(),
        window: Some(200_000),
        capabilities: Some(Capabilities {
            reasoning: true,
            reasoning_levels: vec!["low".into()],
            max_output_tokens: Some(64_000),
            ..Capabilities::default()
        }),
    });
    round(Config {
        api_key: String::new(),
        base_url: "https://x".into(),
        method: "oauth".into(),
        auth: Some(Tokens {
            access_token: "a".into(),
            expires_at: Some("2026".into()),
            client: Some(json::parse(r#"{"id":"c"}"#).unwrap()),
            ..Tokens::default()
        }),
    });
    round(Call {
        url: "https://x".into(),
        headers: vec![("a".into(), "b".into())],
        body: None,
    });
    round(Page {
        models: Vec::new(),
        next: Some("2".into()),
    });
    round(Plan {
        plan: Some("max".into()),
        windows: vec![Window {
            id: "5h".into(),
            label: "Session".into(),
            used_percent: 12.5,
            resets_at: None,
            starts_at: None,
        }],
    });
    round(Platform {
        os: "macos".into(),
        arch: "aarch64".into(),
    });
    round(
        Settings::default()
            .with("api", "https://x")
            .with("models", "a b"),
    );
}

#[test]
fn what_a_provider_declares_once_crosses_the_wire_unchanged() {
    round(Info {
        id: "claude",
        name: "Claude",
        label: "Anthropic",
        access: Access::Browser,
        rank: 1,
        window: 200_000,
        framing: Framing::Sse,
    });
    round(vec![Setting {
        key: "api",
        default: "https://api",
    }]);
    round(Routing {
        owns: vec!["claude-"],
        serves_all: false,
        aliases: vec![("opus", "claude-opus")],
        tier_models: vec![("small", "claude-haiku")],
    });
    let rates = Rates {
        input: 3.0,
        output: 15.0,
        cache_read: 0.3,
        cache_write: CacheWrite::Timed {
            short: 3.75,
            long: 6.0,
        },
    };
    let price = Price {
        rates,
        tiers: vec![Tier {
            above: 200_000,
            rates,
        }],
        audio: None,
        search: Some(Search {
            usd: 0.01,
            per: SearchUnit::Query,
        }),
    };
    round(Pricing {
        prices: Prices(vec![(
            "claude-opus".into(),
            vec![Dated {
                from: Some("2026-01-01"),
                price,
            }],
        )]),
        prefixes: vec!["us."],
        date: "2026-12-01",
        later_discount: Some(0.5),
        search_price: None,
    });
}

#[test]
fn a_value_of_the_wrong_shape_is_refused_with_the_field_named() {
    let wrong = json::parse(r#"{"id":"p:m","label":3}"#).unwrap();
    let refused = take::<Model>(&wrong).unwrap_err();
    assert!(refused.starts_with("label:"), "{refused}");
    let unknown = json::parse(r#"{"type":"nope"}"#).unwrap();
    assert!(take::<Event>(&unknown).is_err());
}
