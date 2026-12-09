use json::Value;
use sdk::Setting;
use std::sync::OnceLock;

const SOURCE: &str = include_str!("../../../../config.toml");

struct Table {
    provider: String,
    settings: Vec<Setting>,
}

fn setting((key, value): &(String, Value)) -> Option<Setting> {
    Some(Setting {
        key: key.clone().leak(),
        default: value.as_str()?.to_string().leak(),
    })
}

fn read(source: &str) -> Result<Vec<Table>, String> {
    let value = toml::parse(source)?;
    let tables = value.as_object().unwrap_or_default().iter();
    let table = |(provider, fields): &(String, Value)| {
        let fields = fields.as_object().unwrap_or_default();
        let settings: Vec<Setting> = fields.iter().filter_map(setting).collect();
        if settings.len() == fields.len() {
            Ok(Table {
                provider: provider.clone(),
                settings,
            })
        } else {
            Err(format!(
                "every value under [{provider}] must be text between quotes"
            ))
        }
    };
    tables.map(table).collect()
}

pub fn of(provider: &str) -> &'static [Setting] {
    static TABLES: OnceLock<Vec<Table>> = OnceLock::new();
    let tables = TABLES.get_or_init(|| read(SOURCE).unwrap_or_default());
    let found = tables.iter().find(|table| table.provider == provider);
    found.map_or(&[], |table| table.settings.as_slice())
}

#[cfg(test)]
mod tests {
    use super::{SOURCE, of, read};
    use crate::registry::registry;

    #[test]
    fn the_file_at_the_root_is_valid_and_has_a_table_for_every_provider() {
        let tables = read(SOURCE).unwrap();
        let providers = registry();
        assert_eq!(tables.len(), providers.len());
        for provider in &providers {
            let id = provider.info().id;
            assert!(!of(id).is_empty(), "config.toml has no [{id}] table");
            assert_eq!(provider.settings(), of(id));
        }
    }

    #[test]
    fn a_value_is_read_as_written_and_an_unknown_provider_has_none() {
        let api = of("grok-subscription")
            .iter()
            .find(|each| each.key == "api");
        assert_eq!(api.map(|each| each.default), Some("https://api.x.ai/v1"));
        assert!(of("nobody").is_empty());
    }

    #[test]
    fn a_value_that_is_not_text_is_refused_with_the_table_name() {
        let error = read("[lines]\nport = 8080\n").err().unwrap();
        assert!(
            error.contains("[lines]") && error.contains("quotes"),
            "{error}"
        );
    }
}
