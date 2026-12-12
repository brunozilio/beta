use crate::console::{Console, Tone, Zone};
use harness::{Spend, Spent};
use sdk::Plan;
use sys::calendar::{instant_seconds, spoken};
use sys::figures::{format_tokens, percent};
use sys::tr;

pub fn summary(spent: &Spent) -> String {
    if spent.calls == 0 {
        return tr!("no calls yet").to_string();
    }
    if let Some(credits) = spent.credits {
        let mut said = crate::tally::metered(spent, format!("{credits:.3}"));
        said.swap(0, 1);
        said.extend(spent.cost.map(|cost| format!("~${cost:.4}")));
        return said.join(" · ");
    }
    let calls = match spent.calls {
        1 => tr!("1 call").to_string(),
        many => tr!("{} calls", many),
    };
    let mut said = vec![
        calls,
        tr!("{} in", format_tokens(spent.prompt())),
        tr!("{} out", format_tokens(spent.output)),
    ];
    if spent.hit_rate().is_some() {
        said.push(tr!(
            "{} from cache",
            percent(spent.cache_read, spent.prompt())
        ));
    }
    said.extend(spent.cost.map(|cost| format!("~${cost:.4}")));
    said.join(" · ")
}

const BAR: usize = 50;

pub fn limits(console: &dyn Console, read: &Result<Plan, String>) -> Vec<String> {
    let paint = |tone: Tone, text: &str| console.tone(tone, text);
    match read {
        Ok(plan) if !plan.windows.is_empty() => drawn(plan, &console.zone(), &paint),
        Ok(_) => vec![paint(
            Tone::Dim,
            tr!("The provider reports no plan limits."),
        )],
        Err(problem) => vec![paint(Tone::Dim, &sys::words::translate(problem))],
    }
}

fn drawn(plan: &Plan, zone: &Zone, paint: &dyn Fn(Tone, &str) -> String) -> Vec<String> {
    let mut lines = Vec::new();
    for each in &plan.windows {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(paint(Tone::Bold, &title(&each.label)));
        let used = each.used_percent.clamp(0.0, 100.0);
        let filled = (((used / 100.0) * BAR as f64).round() as usize).min(BAR);
        lines.push(format!(
            "{}{}  {}",
            paint(Tone::Accent, &"█".repeat(filled)),
            paint(Tone::Dim, &"█".repeat(BAR - filled)),
            tr!("{}% used", used.round())
        ));
        if let Some(reset) = each.resets_at.as_deref().and_then(instant_seconds) {
            let said = tr!("Resets {} ({})", spoken(reset + zone.offset), zone.name);
            lines.push(paint(Tone::Dim, &said));
        }
    }
    lines
}

fn title(label: &str) -> String {
    match label {
        "Week" => tr!("Current week (all models)").to_string(),
        "Session (5 h)" => tr!("Current session").to_string(),
        other => other
            .strip_prefix("Week (")
            .map_or_else(|| other.to_string(), |rest| tr!("Current week ({}", rest)),
    }
}

pub fn parts(spend: &Spend) -> Vec<String> {
    let parts = spend.parts();
    if parts.is_empty() {
        return vec![summary(&Spent::default())];
    }
    let mut lines = table(&parts);
    let tasks = spend.tasks();
    if !tasks.is_empty() {
        lines.push(String::new());
        lines.push(tr!("By task").to_string());
        lines.extend(table(&tasks));
    }
    lines.push(String::new());
    lines.push(
        tr!("Credits are what the provider metered; the cost is estimated from its price list.")
            .to_string(),
    );
    lines
}

fn table(groups: &[Spent]) -> Vec<String> {
    let width = groups
        .iter()
        .map(|spent| spent.part.len())
        .max()
        .unwrap_or(0);
    let line = |spent: &Spent| format!("{:<width$}  {}", spent.part, summary(spent));
    groups.iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::{drawn, parts, summary, title};
    use crate::console::{Tone, Zone};
    use harness::{Call, Spend, Spent};
    use sdk::{Plan, Usage, Window};

    #[test]
    fn each_plan_window_is_a_title_a_bar_the_share_used_and_the_local_reset() {
        let window = |label: &str, used_percent: f64| Window {
            id: String::new(),
            label: label.to_string(),
            used_percent,
            resets_at: Some("2026-12-11T01:00:00.382Z".to_string()),
            starts_at: None,
        };
        let plan = Plan {
            plan: None,
            windows: vec![window("Week", 81.0), window("Week (Fable)", 99.1)],
        };
        let zone = Zone {
            name: "America/Sao_Paulo".to_string(),
            offset: -10_800,
        };
        let paint = |tone: Tone, text: &str| match tone {
            Tone::Accent => format!("[{}]", text.chars().count()),
            Tone::Dim => format!("<{text}>"),
            Tone::Bold => format!("*{text}*"),
        };
        let shown = drawn(&plan, &zone, &paint);
        let dim = "█".repeat(9);
        assert_eq!(shown[0], "*Current week (all models)*");
        assert_eq!(shown[1], format!("[41]<{dim}>  81% used"));
        assert_eq!(shown[2], "<Resets Dec 10 at 10pm (America/Sao_Paulo)>");
        assert_eq!(shown[3], "");
        assert_eq!(shown[4], "*Current week (Fable)*");
        assert_eq!(shown[5], "[50]<>  99% used");
        assert_eq!(title("Session (5 h)"), "Current session");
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
            cost: Some(0.0123),
            ..Spent::default()
        };
        assert_eq!(
            summary(&full),
            "3 calls · 1.0k in · 40 out · 75% from cache · ~$0.0123"
        );
        let metered = Spent {
            calls: 48,
            input: 2_900_000,
            peak: 81_000,
            output: 12_000,
            credits: Some(3.1),
            ..Spent::default()
        };
        assert_eq!(
            summary(&metered),
            "48 calls · 3.100 credits · context up to 81.0k · 12.0k out"
        );
        assert_eq!(summary(&Spent::default()), "no calls yet");
    }

    #[test]
    fn a_session_without_calls_says_so_in_one_line() {
        assert_eq!(parts(&Spend::default()), vec!["no calls yet"]);
    }

    #[test]
    fn the_calls_made_on_a_task_add_up_under_its_id() {
        let call = |part: &str, task: Option<&str>| Call {
            part: part.to_string(),
            model: "kiro:claude-sonnet".to_string(),
            at: 0,
            took: 0,
            usage: Usage {
                credits: Some(0.5),
                ..Usage::default()
            },
            cost: None,
            task: task.map(str::to_string),
        };
        let spend = Spend::new(vec![
            call("main", None),
            call("main", Some("ABC-1")),
            call("implementer-1", Some("ABC-1")),
        ]);
        let lines = parts(&spend);
        let at = lines.iter().position(|line| line == "By task").unwrap();
        assert!(lines[at + 1].starts_with("ABC-1  2 calls"), "{lines:?}");
        assert!(lines[at + 1].contains("1.000 credits"), "{lines:?}");
        assert!(!parts(&Spend::new(vec![call("main", None)])).contains(&"By task".to_string()));
    }
}
