use crate::console::{Console, Tone};
use builtin::store::JsonFiles;
use harness::{Session, Spent};
use toolbox::figures::{format_tokens, percent};
use words::tr;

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

pub fn replay(console: &dyn Console, session: &Session, kept: &JsonFiles) -> Result<(), String> {
    let tallies = kept.tallies(session.id(), session.messages());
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
mod tests;
