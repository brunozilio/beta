use plugin::host::open;
use signing::{Signer, Signing};
use std::path::Path;

#[test]
fn the_program_started_as_a_plugin_offers_what_the_library_offers_and_signs_alike() {
    let manifest = plugin::manifest::read(include_str!("../plugin.toml")).unwrap();
    let folder = Path::new(env!("CARGO_BIN_EXE_development-workflow"))
        .parent()
        .unwrap();
    let started = local::plugin::start(folder, &manifest.command).unwrap();
    let opened = open(manifest, started.output, Box::new(started.input)).unwrap();
    let offer = development_workflow::offer().unwrap();
    assert_eq!(opened.connectors, offer.connectors);
    assert_eq!(opened.watches, offer.watches);
    assert_eq!(opened.words, offer.words);
    assert_eq!(opened.skills, offer.skills);
    assert_eq!(opened.agents, offer.agents);
    assert!(opened.providers.is_empty() && opened.tiers.is_empty());
    let key = format!("vera01es-{}", "0123456789abcdef".repeat(8));
    let signing = Signing {
        method: "GET",
        url: "https://api.veracode.com/appsec/v1/applications?page=0&size=1",
        user: "vera01ei-00112233445566778899aabbccddeeff",
        secret: &key,
        now_ms: 1_700_000_000_123,
        nonce: "000102030405060708090a0b0c0d0e0f",
    };
    let remote = &opened.signers[0];
    assert_eq!(remote.scheme(), "veracode");
    assert_eq!(
        remote.sign(&signing),
        development_workflow::Veracode.sign(&signing)
    );
    let bad = Signing {
        secret: "bad",
        ..signing
    };
    assert!(remote.sign(&bad).is_err());
}

#[test]
fn the_manifest_names_the_program_cargo_builds() {
    let manifest = plugin::manifest::read(include_str!("../plugin.toml")).unwrap();
    assert_eq!(manifest.name, "development-workflow");
    assert_eq!(manifest.command, env!("CARGO_PKG_NAME"));
}
