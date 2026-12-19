use plugin::host::{Opened, open};
use sdk::{Config, EncodeInput, Event, Frame};
use std::path::Path;
use testkit::Bench;

fn opened() -> Result<Opened, String> {
    let manifest = plugin::manifest::read(include_str!("../plugin.toml"))?;
    let program = Path::new(env!("CARGO_BIN_EXE_provider-claude"));
    let folder = program.parent().ok_or("the program has no folder")?;
    let started = local::plugin::start(folder, &manifest.command)?;
    open(manifest, started.output, Box::new(started.input))
}

#[test]
fn the_program_started_as_a_plugin_offers_the_provider_its_sign_in_and_its_tiers() {
    let opened = opened().unwrap();
    let offer = provider_claude::offer();
    assert_eq!(
        plugin::manifest::read(include_str!("../plugin.toml")).map(|manifest| manifest.name),
        Ok(env!("CARGO_PKG_NAME").to_string())
    );
    assert_eq!(opened.words, offer.words);
    let [remote] = opened.providers.as_slice() else {
        panic!("one provider expected, got {}", opened.providers.len());
    };
    let local = &offer.providers[0];
    assert_eq!(remote.info(), local.info());
    assert_eq!(remote.settings(), local.settings());
    assert_eq!(remote.pricing(), local.pricing());
    assert_eq!(remote.session().is_some(), local.session().is_some());
    assert_eq!(opened.tiers.len(), provider_claude::claude::TIERS.len());
    assert_eq!(opened.sign_ins[0].id(), "claude");
}

#[test]
fn a_claude_turn_is_encoded_and_its_stream_read_by_the_plugin_program() {
    let opened = opened().unwrap();
    let claude = &opened.providers[0];
    let offer = provider_claude::offer();
    let local = &offer.providers[0];
    let bench = Bench::default();
    let ctx = bench.ctx();
    let config = Config {
        api_key: "sk-test".into(),
        ..Config::default()
    };
    let base = claude.base(&ctx, &config);
    assert_eq!(base, local.base(&ctx, &config));
    let turn = testkit::turn();
    let input = EncodeInput {
        turn: &turn,
        model: None,
        config: &config,
        base: &base,
    };
    let mut request = claude.encode(&ctx, &input).unwrap();
    let expected = local.encode(&ctx, &input).unwrap();
    assert_eq!(request.url, expected.url);
    assert_eq!(request.headers, expected.headers);
    assert_eq!(request.body, expected.body);
    let sse = |event: &str, data: &str| Frame::Sse {
        event: event.into(),
        data: data.into(),
    };
    let frames = [
        sse(
            "message_start",
            r#"{"type":"message_start","message":{"model":"claude-x","usage":{"input_tokens":3}}}"#,
        ),
        sse(
            "content_block_start",
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        ),
        sse(
            "content_block_delta",
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"hi"}}"#,
        ),
    ];
    let events = claude.frame(&mut request.state, &frames, false).unwrap();
    assert!(events.contains(&Event::Text("hi".into())), "{events:?}");
}
