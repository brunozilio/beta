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
