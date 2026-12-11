use plugin::host::open;
use std::path::Path;

#[test]
fn the_program_started_as_a_plugin_offers_what_the_library_offers() {
    let manifest = plugin::manifest::read(include_str!("../plugin.toml")).unwrap();
    assert_eq!(manifest.version, env!("CARGO_PKG_VERSION"));
    let folder = Path::new(env!("CARGO_BIN_EXE_confluence"))
        .parent()
        .unwrap();
    let started = local::plugin::start(folder, &manifest.command).unwrap();
    let opened = open(manifest, started.output, Box::new(started.input)).unwrap();
    let offer = confluence::offer().unwrap();
    assert_eq!(opened.connectors, offer.connectors);
    assert_eq!(opened.watches, offer.watches);
    assert_eq!(opened.words, offer.words);
    assert!(opened.signers.is_empty() && opened.providers.is_empty());
}
