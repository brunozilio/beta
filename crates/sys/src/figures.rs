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
mod tests {
    use super::*;

    #[test]
    fn tokens_and_plurals() {
        assert_eq!(format_tokens(999), "999");
        assert_eq!(format_tokens(1500), "1.5k");
        assert_eq!(format_tokens(1_000_000), "1m");
        assert_eq!(format_tokens(1_250_000), "1.2m");
        assert_eq!(plural(1, "line"), "1 line");
        assert_eq!(plural(2, "file"), "2 files");
    }

    #[test]
    fn percent_keeps_small_shares_readable() {
        assert_eq!(percent(0, 100), "0%");
        assert_eq!(percent(1, 10_000), "<0.1%");
        assert_eq!(percent(4, 1_000), "0.4%");
        assert_eq!(percent(93, 100), "93%");
        assert_eq!(percent(5, 0), "0%");
    }
}
