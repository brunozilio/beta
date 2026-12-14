use plugin::host::open;
use signing::{Signer, Signing};
use std::path::Path;

#[test]
fn the_program_started_as_a_plugin_offers_the_service_and_signs_as_the_signer_does_in_process() {
    let manifest = plugin::manifest::read(include_str!("../plugin.toml")).unwrap();
    assert_eq!(manifest.version, env!("CARGO_PKG_VERSION"));
    let folder = Path::new(env!("CARGO_BIN_EXE_veracode")).parent().unwrap();
    let started = local::plugin::start(folder, &manifest.command).unwrap();
    let opened = open(manifest, started.output, Box::new(started.input)).unwrap();
    let offer = veracode::offer().unwrap();
    assert_eq!(opened.connectors, offer.connectors);
    assert_eq!(opened.words, offer.words);
    let key = format!("vera01es-{}", "0123456789abcdef".repeat(8));
    let signing = Signing {
        method: "GET",
        url: "https://api.veracode.com/appsec/v1/applications?page=0&size=1",
        user: "vera01ei-3ddaeeb10ca690df3fee5e3bd1c329fa",
        secret: &key,
        now_ms: 1_700_000_000_123,
        nonce: "000102030405060708090a0b0c0d0e0f",
    };
    let remote = &opened.signers[0];
    assert_eq!(remote.scheme(), "veracode");
    assert_eq!(remote.sign(&signing), veracode::Veracode.sign(&signing));
    let bad = Signing {
        secret: "bad",
        ..signing
    };
    assert!(remote.sign(&bad).is_err());
}
