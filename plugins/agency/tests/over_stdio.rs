use plugin::host::open;
use std::path::Path;

#[test]
fn the_program_started_as_a_plugin_brings_every_skill_and_agent() {
    let manifest = plugin::manifest::read(include_str!("../plugin.toml")).unwrap();
    assert_eq!(manifest.version, env!("CARGO_PKG_VERSION"));
    let folder = Path::new(env!("CARGO_BIN_EXE_agency")).parent().unwrap();
    let started = local::plugin::start(folder, &manifest.command).unwrap();
    let opened = open(manifest, started.output, Box::new(started.input)).unwrap();
    let offer = agency::offer();
    assert_eq!(opened.skills, offer.skills);
    assert_eq!(opened.agents, offer.agents);
    assert!(opened.providers.is_empty() && opened.connectors.is_empty());
}
