use toolbox::figures::format_tokens;
use words::tr;

const KEY_GAP: usize = 3;

pub type Row = (String, String);

pub fn rows(rows: &[Row]) -> Vec<String> {
    let width = rows.iter().map(|(key, _)| key.chars().count()).max();
    let width = width.unwrap_or_default() + KEY_GAP;
    let line = |(key, value): &Row| format!("{key:<width$}{value}").trim_end().to_string();
    rows.iter().map(line).collect()
}

pub fn row(key: &str, value: String) -> Row {
    (key.to_string(), value)
}

pub fn rate(part: u64, whole: u64) -> String {
    if whole == 0 {
        return none();
    }
    let share = part as f64 * 100.0 / whole as f64;
    let (part, whole) = (format_tokens(part), format_tokens(whole));
    format!("{share:.1}%  ({part}/{whole})")
}

pub fn each(part: u64, whole: u64) -> String {
    if whole == 0 {
        return none();
    }
    tr!("{} per task", format!("{:.2}", part as f64 / whole as f64))
}

pub fn none() -> String {
    "—".to_string()
}

pub fn duration(ms: u64) -> String {
    let seconds = ms / 1000;
    match seconds {
        0..60 => format!("{:.1}s", ms as f64 / 1000.0),
        60..3_600 => format!("{}m {}s", seconds / 60, seconds % 60),
        _ => format!("{}h {}m", seconds / 3_600, seconds % 3_600 / 60),
    }
}

pub fn median(values: &[u64]) -> Option<u64> {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let middle = sorted.len() / 2;
    match sorted.len() {
        0 => None,
        even if even % 2 == 0 => Some((sorted[middle - 1] + sorted[middle]) / 2),
        _ => Some(sorted[middle]),
    }
}

pub fn spread(values: &[u64]) -> String {
    match median(values) {
        Some(middle) => {
            let mean = values.iter().sum::<u64>() / values.len() as u64;
            tr!("median {} · mean {}", duration(middle), duration(mean))
        }
        None => none(),
    }
}

pub fn dollars(cost: f64) -> String {
    if cost < 1.0 {
        format!("${cost:.4}")
    } else {
        format!("${cost:.2}")
    }
}

pub fn counts(counts: &[(String, u64)], most: usize) -> String {
    if counts.is_empty() {
        return none();
    }
    let shown = counts.iter().take(most);
    let named: Vec<String> = shown
        .map(|(name, count)| format!("{name} {count}"))
        .collect();
    named.join(" · ")
}

#[cfg(test)]
mod tests;
