use super::{SOURCES, all, of};
use sdk::Provider;

#[test]
fn the_provider_reads_its_settings_from_its_own_table() {
    let tables = all(SOURCES).unwrap();
    let named: Vec<&str> = tables.iter().map(|table| table.provider.as_str()).collect();
    assert_eq!(named, ["kiro"]);
    assert!(!of("kiro").is_empty());
    assert_eq!(crate::kiro::Kiro.settings(), of("kiro"));
}
