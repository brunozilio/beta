use harness::{Spend, Spent};
use sdk::Plan;
use sys::figures::{format_tokens, percent, plural};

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

const BAR: usize = 20;

pub fn plan(read: &Result<Plan, String>) -> Vec<String> {
    let plan = match read {
        Ok(plan) if !plan.windows.is_empty() => plan,
        Ok(_) => return vec!["Plan limits: the provider reported none".to_string()],
        Err(problem) => return vec![format!("Plan limits: {problem}")],
    };
    let width = plan
        .windows
        .iter()
        .map(|each| each.label.chars().count())
        .max()
        .unwrap_or(0);
    let mut lines = vec!["Plan limits".to_string()];
    for each in &plan.windows {
        let used = each.used_percent.clamp(0.0, 100.0);
        let filled = ((used / 100.0) * BAR as f64).round() as usize;
        let bar = format!(
            "{}{}",
            "█".repeat(filled),
            "░".repeat(BAR - filled.min(BAR))
        );
        let resets = each.resets_at.as_deref().map(when).unwrap_or_default();
        lines.push(
            format!("  {:<width$}  {bar} {used:>5.1}%  {resets}", each.label)
                .trim_end()
                .to_string(),
        );
    }
    lines
}

fn when(instant: &str) -> String {
    let day = instant.get(..10).unwrap_or(instant);
    let time = instant.get(11..16).unwrap_or_default();
    format!("resets {day} {time} UTC").replace("  ", " ")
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
    use super::{parts, plan, summary};
    use harness::{Spend, Spent};
    use sdk::{Plan, Window};

    #[test]
    fn plan_limits_show_a_bar_the_percent_and_the_reset_or_say_why_they_are_missing() {
        let week = Window {
            id: "seven_day_fable".to_string(),
            label: "Week (Fable)".to_string(),
            used_percent: 99.1,
            resets_at: Some("2026-12-11T01:00:00.382Z".to_string()),
            starts_at: None,
        };
        let shown = plan(&Ok(Plan {
            plan: None,
            windows: vec![week],
        }));
        assert_eq!(shown[0], "Plan limits");
        assert!(
            shown[1].starts_with("  Week (Fable)  ████████████████████"),
            "{}",
            shown[1]
        );
        assert!(
            shown[1].ends_with(" 99.1%  resets 2026-12-11 01:00 UTC"),
            "{}",
            shown[1]
        );
        assert_eq!(
            plan(&Err("kiro does not report plan limits".to_string())),
            vec!["Plan limits: kiro does not report plan limits"]
        );
    }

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
