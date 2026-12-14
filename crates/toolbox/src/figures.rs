pub fn format_tokens(tokens: u64) -> String {
    if tokens < 1000 {
        tokens.to_string()
    } else if tokens >= 1_000_000 {
        let millions = format!("{:.1}", tokens as f64 / 1_000_000.0);
        format!("{}m", millions.trim_end_matches(".0"))
    } else {
        format!("{:.1}k", tokens as f64 / 1000.0)
    }
}

pub fn plural(count: usize, noun: &str) -> String {
    let suffix = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{suffix}")
}

pub fn percent(part: u64, whole: u64) -> String {
    if whole == 0 {
        return "0%".to_string();
    }
    let share = part as f64 * 100.0 / whole as f64;
    match share {
        0.0 => "0%".to_string(),
        tiny if tiny < 0.1 => "<0.1%".to_string(),
        small if small < 1.0 => format!("{small:.1}%"),
        large => format!("{}%", large.round()),
    }
}

#[cfg(test)]
mod tests;
