const NAMES: [&str; 2] = ["NO_PROXY", "no_proxy"];

fn for_curl(value: &str) -> String {
    value
        .split([',', ';', '|', ' ', '\t'])
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| match entry.strip_prefix("*.") {
            Some(rest) => format!(".{rest}"),
            None => entry.to_string(),
        })
        .collect::<Vec<_>>()
        .join(",")
}

pub fn rewritten() -> Vec<(&'static str, String)> {
    NAMES
        .iter()
        .filter_map(|name| {
            let value = std::env::var(name).ok()?;
            let fixed = for_curl(&value);
            (fixed != value).then_some((*name, fixed))
        })
        .collect()
}

#[cfg(test)]
mod tests;
