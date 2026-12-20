use remote::Listed;
use ui::fleet::{Group, Mark, Row};
use ui::safe;
use words::tr;

const COMPLETED: &str = "completed";
const FAILED: &str = "failed";
const SECOND: u64 = 1_000;
const UNITS: [(u64, &str); 4] = [
    (86_400 * SECOND, "d"),
    (3_600 * SECOND, "h"),
    (60 * SECOND, "m"),
    (SECOND, "s"),
];

pub fn age(since: u64, now: u64) -> String {
    if since == 0 {
        return String::new();
    }
    let elapsed = now.saturating_sub(since);
    let (size, unit) = UNITS
        .iter()
        .find(|(size, _)| elapsed >= *size)
        .copied()
        .unwrap_or((SECOND, "s"));
    format!("{}{unit}", elapsed / size)
}

fn finished(listed: &Listed) -> bool {
    listed.outcome == COMPLETED || listed.outcome == FAILED
}

fn group(listed: &Listed) -> Group {
    if listed.ended || (finished(listed) && listed.state == "idle") {
        Group::Completed
    } else if listed.state == "working" {
        Group::Working
    } else {
        Group::NeedsInput
    }
}

fn mark(listed: &Listed) -> Mark {
    match (listed.state.as_str(), listed.outcome.as_str()) {
        ("working", _) => Mark::Working,
        (_, COMPLETED) => Mark::Done,
        (_, FAILED) => Mark::Failed,
        ("ended", _) => Mark::Stopped,
        _ => Mark::Waiting,
    }
}

fn said(listed: &Listed) -> String {
    match listed.state.as_str() {
        "waiting" => tr!("waiting for your answer").to_string(),
        "working" if listed.said.is_empty() => tr!("working").to_string(),
        _ => safe::text(&listed.said),
    }
}

fn row(listed: &Listed, current: &str, now: u64) -> Row {
    let here = listed.id == current && !listed.ended;
    let title = match listed.title.trim() {
        "" if here => tr!("current session"),
        "" => tr!("new session"),
        title => title,
    };
    Row {
        id: listed.id.clone(),
        title: safe::text(title),
        said: said(listed),
        age: age(listed.touched, now),
        group: group(listed),
        mark: mark(listed),
        current: here,
        live: !listed.ended,
        stoppable: !listed.ended && !here && listed.origin == "phone",
    }
}

pub fn rows(listed: &[Listed], current: &str, now: u64) -> Vec<Row> {
    let mut sorted: Vec<&Listed> = listed.iter().collect();
    sorted.sort_by_key(|each| std::cmp::Reverse(each.touched));
    let mut rows: Vec<Row> = sorted
        .into_iter()
        .map(|each| row(each, current, now))
        .collect();
    rows.sort_by_key(|row| row.group as u8);
    rows
}

#[cfg(test)]
mod tests;
