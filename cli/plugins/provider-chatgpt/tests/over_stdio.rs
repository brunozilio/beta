use plugin::host::open;
use sdk::{Config, EncodeInput, Tokens};
use std::path::Path;
use testkit::Bench;

fn subscribed() -> Config {
    Config {
        auth: Some(Tokens {
            access_token: "a".into(),
            refresh_token: "r".into(),
            account_id: "account-1".into(),
            ..Tokens::default()
        }),
        ..Config::default()
    }
}

#[test]
fn the_program_started_as_a_plugin_offers_the_provider_and_encodes_its_turns() {
    let manifest = plugin::manifest::read(include_str!("../plugin.toml")).unwrap();
    assert_eq!(manifest.name, env!("CARGO_PKG_NAME"));
    let folder = Path::new(env!("CARGO_BIN_EXE_provider-chatgpt"))
        .parent()
        .unwrap();
    let started = local::plugin::start(folder, &manifest.command).unwrap();
    let opened = open(manifest, started.output, Box::new(started.input)).unwrap();
    let offer = provider_chatgpt::offer();
    assert_eq!(opened.words, offer.words);
    let [remote] = opened.providers.as_slice() else {
        panic!("one provider expected, got {}", opened.providers.len());
    };
    let local = &offer.providers[0];
    assert_eq!(remote.info(), local.info());
    assert_eq!(remote.settings(), local.settings());
    assert_eq!(opened.tiers.len(), provider_chatgpt::chatgpt::TIERS.len());
    assert_eq!(opened.sign_ins[0].id(), "openai");
    assert_eq!(remote.pricing(), local.pricing());
    let bench = Bench::default();
    let ctx = bench.ctx();
    for config in [
        subscribed(),
        Config {
            api_key: "sk-test".into(),
            ..Config::default()
        },
    ] {
        let base = remote.base(&ctx, &config);
        assert_eq!(base, local.base(&ctx, &config));
        let turn = testkit::turn();
        let input = EncodeInput {
            turn: &turn,
            model: None,
            config: &config,
            base: &base,
        };
        let sent = remote.encode(&ctx, &input);
        let expected = local.encode(&ctx, &input);
        assert_eq!(
            sent.as_ref()
                .map(|call| (&call.url, &call.headers, &call.body))
                .map_err(|refused| &refused.message),
            expected
                .as_ref()
                .map(|call| (&call.url, &call.headers, &call.body))
                .map_err(|refused| &refused.message)
        );
    }
}
