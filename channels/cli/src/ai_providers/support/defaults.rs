use json::Value;
use sdk::Setting;
use std::sync::OnceLock;

const SOURCES: &[&str] = &[include_str!("../compatible/config.toml")];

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
mod tests;
