use builtin::ai_providers::support::defaults::{Table, all, among};
use sdk::Setting;
use std::sync::OnceLock;

const SOURCES: &[&str] = &[include_str!("kiro/config.toml")];

pub fn of(provider: &str) -> &'static [Setting] {
    static TABLES: OnceLock<Vec<Table>> = OnceLock::new();
    among(
        TABLES.get_or_init(|| all(SOURCES).unwrap_or_default()),
        provider,
    )
}

#[cfg(test)]
mod tests {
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
}
