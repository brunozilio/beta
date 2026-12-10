use harness::{Spend, Spent};
use ui::gauge::percent;
use ui::theme::{format_tokens, plural};

const ESTIMATE: &str =
    "Credits are what the provider metered; the cost is estimated from its price list.";

pub fn summary(spent: &Spent) -> String {
    if spent.calls == 0 {
        return "no calls yet".to_string();
    }
    let mut said = vec![
        plural(spent.calls as usize, "call"),
        format!("{} in", format_tokens(spent.prompt())),
        format!("{} out", format_tokens(spent.output)),
    ];
    if spent.hit_rate().is_some() {
        said.push(format!(
            "{} from cache",
            percent(spent.cache_read, spent.prompt())
        ));
    }
    said.extend(spent.credits.map(|credits| format!("{credits:.3} credits")));
    said.extend(spent.cost.map(|cost| format!("~${cost:.4}")));
    said.join(" · ")
}

pub fn parts(spend: &Spend) -> Vec<String> {
    let parts = spend.parts();
    if parts.is_empty() {
        return vec![summary(&Spent::default())];
    }
    let width = parts
        .iter()
        .map(|spent| spent.part.len())
        .max()
        .unwrap_or(0);
    let line = |spent: &Spent| format!("{:<width$}  {}", spent.part, summary(spent));
    let mut lines: Vec<String> = parts.iter().map(line).collect();
    lines.push(String::new());
    lines.push(ESTIMATE.to_string());
    lines
}

#[cfg(test)]
mod tests {
    use super::{parts, summary};
    use harness::{Spend, Spent};

    #[test]
    fn a_summary_names_only_what_the_provider_reported() {
        let plain = Spent {
            calls: 1,
            input: 1500,
            output: 20,
            ..Spent::default()
        };
        assert_eq!(summary(&plain), "1 call · 1.5k in · 20 out");
        let full = Spent {
            calls: 3,
            input: 250,
            cache_read: 750,
            output: 40,
            cached: true,
            credits: Some(0.25),
            cost: Some(0.0123),
            ..Spent::default()
        };
        assert_eq!(
            summary(&full),
            "3 calls · 1.0k in · 40 out · 75% from cache · 0.250 credits · ~$0.0123"
        );
        assert_eq!(summary(&Spent::default()), "no calls yet");
    }

    #[test]
    fn a_session_without_calls_says_so_in_one_line() {
        assert_eq!(parts(&Spend::default()), vec!["no calls yet"]);
    }
}
