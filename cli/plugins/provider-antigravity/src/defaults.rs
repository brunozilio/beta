use builtin::ai_providers::support::defaults::{Table, all, among};
use sdk::Setting;
use std::sync::OnceLock;

const SOURCES: &[&str] = &[include_str!("antigravity/config.toml")];

pub fn of(provider: &str) -> &'static [Setting] {
    static TABLES: OnceLock<Vec<Table>> = OnceLock::new();
    among(
        TABLES.get_or_init(|| all(SOURCES).unwrap_or_default()),
        provider,
    )
}

#[cfg(test)]
mod tests;
