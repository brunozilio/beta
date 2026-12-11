use json::Value;
use sdk::Setting;
use std::sync::OnceLock;

const SOURCES: &[&str] = &[
    include_str!("../kiro/config.toml"),
    include_str!("../compatible/config.toml"),
];

pub struct Table {
    pub provider: String,
    pub settings: Vec<Setting>,
}

fn setting((key, value): &(String, Value)) -> Option<Setting> {
    Some(Setting {
        key: key.clone().leak(),
        default: value.as_str()?.to_string().leak(),
    })
}

pub fn all(sources: &[&str]) -> Result<Vec<Table>, String> {
    let mut tables = Vec::new();
    for source in sources {
        tables.extend(read(source)?);
    }
    Ok(tables)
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

pub fn among<'a>(tables: &'a [Table], provider: &str) -> &'a [Setting] {
    let found = tables.iter().find(|table| table.provider == provider);
    found.map_or(&[], |table| table.settings.as_slice())
}

pub fn of(provider: &str) -> &'static [Setting] {
    static TABLES: OnceLock<Vec<Table>> = OnceLock::new();
    among(
        TABLES.get_or_init(|| all(SOURCES).unwrap_or_default()),
        provider,
    )
}

#[cfg(test)]
mod tests {
    use super::{SOURCES, all, of, read};
    use crate::ai_providers::registry::registry;

    #[test]
    fn every_provider_built_in_has_its_own_table_and_no_other_is_carried() {
        let tables = all(SOURCES).unwrap();
        let named: Vec<&str> = tables.iter().map(|table| table.provider.as_str()).collect();
        let providers = registry();
        let ids: Vec<&str> = providers.iter().map(|each| each.info().id).collect();
        assert_eq!(named, ids);
        for provider in &providers {
            let id = provider.info().id;
            assert!(
                !of(id).is_empty(),
                "the {id} provider has no config.toml table"
            );
            assert_eq!(provider.settings(), of(id));
        }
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

    #[test]
    fn a_value_that_is_not_text_is_refused_with_the_table_name() {
        let error = read("[lines]\nport = 8080\n").err().unwrap();
        assert!(
            error.contains("[lines]") && error.contains("quotes"),
            "{error}"
        );
    }
}
