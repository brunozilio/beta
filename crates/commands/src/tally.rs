use crate::console::{Console, Tone};
use harness::{Session, Spent};
use sys::figures::{format_tokens, percent};
use sys::tr;

pub fn line(spent: &Spent, elapsed_ms: u64) -> Option<String> {
    if spent.calls == 0 {
        return None;
    }
    let mut parts = vec![duration(elapsed_ms)];
    if let Some(credits) = spent.credits {
        parts.extend(metered(spent, format!("{credits:.2}")));
    } else {
        parts.push(tr!("{} in", format_tokens(spent.prompt())));
        parts.push(tr!("{} out", format_tokens(spent.output)));
        if spent.hit_rate().is_some() {
            parts.push(tr!("{} cached", percent(spent.cache_read, spent.prompt())));
        }
        parts.extend(spent.cost.map(dollars));
    }
    if spent.took > 0 && spent.output > 0 {
        let rate = spent.output as f64 * 1000.0 / spent.took as f64;
        parts.push(format!("{rate:.1} tok/s"));
    }
    Some(parts.join(" · "))
}

pub fn replay(console: &dyn Console, session: &Session) -> Result<(), String> {
    let tallies = session.tallies();
    let lines: Vec<(usize, String)> = tallies
        .iter()
        .filter_map(|tally| Some((tally.after, line(&tally.spent, tally.took)?)))
        .map(|(after, said)| (after, format!("  {}", console.tone(Tone::Dim, &said))))
        .collect();
    console.replay(session.messages(), &lines)
}

pub fn metered(spent: &Spent, credits: String) -> Vec<String> {
    let calls = match spent.calls {
        1 => tr!("1 call").to_string(),
        many => tr!("{} calls", many),
    };
    vec![
        tr!("{} credits", credits),
        calls,
        tr!("context up to {}", format_tokens(spent.peak)),
        tr!("{} out", format_tokens(spent.output)),
    ]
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
    fn a_metered_turn_leads_with_credits_and_the_largest_context_not_the_resent_sum() {
        let metered = Spent {
            calls: 48,
            input: 2_900_000,
            peak: 81_000,
            took: 0,
            credits: Some(3.1),
            cost: Some(9.0),
            ..spent()
        };
        assert_eq!(
            line(&metered, 1_000).as_deref(),
            Some("1.0s · 3.10 credits · 48 calls · context up to 81.0k · 640 out")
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
