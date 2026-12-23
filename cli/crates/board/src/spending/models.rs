use super::filter::NONE;

const DAY: usize = 8;

pub fn provider(model: &str) -> &str {
    let named = model.split_once(':').map(|(provider, _)| provider);
    named.filter(|name| !name.is_empty()).unwrap_or(NONE)
}

pub fn bare(model: &str) -> &str {
    let named = model.split_once(':').map_or(model, |(_, name)| name);
    named.rsplit('/').next().unwrap_or(named)
}

pub fn plain(model: &str) -> String {
    let name = bare(model).to_lowercase().replace('.', "-");
    let dated = name
        .rsplit_once('-')
        .filter(|(_, last)| last.len() == DAY && last.bytes().all(|byte| byte.is_ascii_digit()));
    match dated.map_or(name.as_str(), |(name, _)| name) {
        "" => NONE.to_string(),
        name => name.to_string(),
    }
}

#[cfg(test)]
mod tests;
