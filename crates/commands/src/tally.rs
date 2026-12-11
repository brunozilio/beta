use harness::Spent;
use sys::figures::{format_tokens, percent};

pub fn line(spent: &Spent, elapsed_ms: u64) -> Option<String> {
    if spent.calls == 0 {
        return None;
    }
    let mut parts = vec![
        duration(elapsed_ms),
        format!("{} in", format_tokens(spent.prompt())),
        format!("{} out", format_tokens(spent.output)),
    ];
    if spent.hit_rate().is_some() {
        parts.push(format!(
            "{} cached",
            percent(spent.cache_read, spent.prompt())
        ));
    }
    if let Some(credits) = spent.credits {
        parts.push(format!("{credits:.2} credits"));
    } else if let Some(cost) = spent.cost {
        parts.push(dollars(cost));
    }
    if spent.took > 0 && spent.output > 0 {
        let rate = spent.output as f64 * 1000.0 / spent.took as f64;
        parts.push(format!("{rate:.1} tok/s"));
    }
    Some(parts.join(" · "))
}

fn duration(ms: u64) -> String {
    let seconds = ms as f64 / 1000.0;
    if seconds < 60.0 {
        return format!("{seconds:.1}s");
    }
    let whole = ms / 1000;
    format!("{}m {}s", whole / 60, whole % 60)
}

fn dollars(cost: f64) -> String {
    if cost < 1.0 {
        format!("${cost:.4}")
    } else {
        format!("${cost:.2}")
    }
}

#[cfg(test)]
mod tests {
    use super::line;
    use harness::Spent;

    fn spent() -> Spent {
        Spent {
            part: "main".to_string(),
            calls: 2,
            input: 1_200,
            output: 640,
            took: 4_000,
            cost: Some(0.0421),
            ..Spent::default()
        }
    }

    #[test]
    fn a_turn_names_its_time_tokens_cost_and_speed() {
        assert_eq!(
            line(&spent(), 3_240).as_deref(),
            Some("3.2s · 1.2k in · 640 out · $0.0421 · 160.0 tok/s")
        );
    }

    #[test]
    fn a_cached_prompt_counts_every_token_sent_and_says_the_share_read_from_cache() {
        let cached = Spent {
            cache_read: 10_800,
            cached: true,
            ..spent()
        };
        let said = line(&cached, 3_240).unwrap_or_default();
        assert!(said.contains("12.0k in"), "{said}");
        assert!(said.contains("90% cached"), "{said}");
    }

    #[test]
    fn credits_replace_the_cost_when_the_provider_meters_them() {
        let metered = Spent {
            credits: Some(0.5),
            cost: None,
            ..spent()
        };
        let said = line(&metered, 1_000).unwrap_or_default();
        assert!(
            said.contains("0.50 credits") && !said.contains('$'),
            "{said}"
        );
    }

    #[test]
    fn a_long_turn_is_said_in_minutes_and_a_large_cost_in_cents() {
        let costly = Spent {
            cost: Some(1.237),
            ..spent()
        };
        let said = line(&costly, 125_400).unwrap_or_default();
        assert!(said.starts_with("2m 5s · "), "{said}");
        assert!(said.contains("$1.24"), "{said}");
    }

    #[test]
    fn a_turn_without_model_calls_says_nothing() {
        assert_eq!(line(&Spent::default(), 800), None);
    }

    #[test]
    fn speed_is_left_out_when_no_call_was_timed() {
        let untimed = Spent {
            took: 0,
            cost: None,
            ..spent()
        };
        assert_eq!(
            line(&untimed, 500).as_deref(),
            Some("0.5s · 1.2k in · 640 out")
        );
    }
}
