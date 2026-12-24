use crate::console::Zone;
use harness::{Spend, Spent};
use sdk::Plan;
use toolbox::calendar::{instant_seconds, spoken};
use toolbox::figures::{format_tokens, percent};
use words::tr;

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
const FILLED: &str = "█";
const FREE: &str = "░";

pub fn limits(zone: &Zone, read: &Result<Plan, String>) -> Vec<String> {
    match read {
        Ok(plan) if !plan.windows.is_empty() => drawn(plan, zone),
        Ok(_) => vec![tr!("The provider reports no plan limits.").to_string()],
        Err(problem) => vec![words::translate(problem)],
    }
}

fn drawn(plan: &Plan, zone: &Zone) -> Vec<String> {
    let mut lines = Vec::new();
    for each in &plan.windows {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(title(&each.label));
        let used = each.used_percent.clamp(0.0, 100.0);
        let filled = (((used / 100.0) * BAR as f64).round() as usize).min(BAR);
        lines.push(format!(
            "{}{}  {}",
            FILLED.repeat(filled),
            FREE.repeat(BAR - filled),
            tr!("{}% used", used.round())
        ));
        if let Some(reset) = each.resets_at.as_deref().and_then(instant_seconds) {
            let at = spoken(reset + zone.offset);
            lines.push(tr!("Resets {} ({})", at, zone.name));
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
mod tests;
