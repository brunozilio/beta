use super::{SOURCES, all, of};
use sdk::Provider;

#[test]
fn the_provider_reads_its_settings_from_its_own_table() {
    let tables = all(SOURCES).unwrap();
    let named: Vec<&str> = tables.iter().map(|table| table.provider.as_str()).collect();
    assert_eq!(named, ["compatible"]);
    assert_eq!(crate::compatible::Compatible.settings(), of("compatible"));
}

#[test]
fn a_value_is_read_as_written_and_an_unknown_provider_has_none() {
    let api = of("compatible").iter().find(|each| each.key == "api");
    assert_eq!(
        api.map(|each| each.default),
        Some("https://api.openai.com/v1")
    );
    assert!(of("nobody").is_empty());
}
