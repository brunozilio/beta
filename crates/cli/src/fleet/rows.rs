use remote::Listed;
use sys::tr;
use ui::fleet::{Group, Mark, Row};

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
        _ => listed.said.clone(),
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
        title: title.to_string(),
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
mod tests {
    use super::*;

    fn listed(id: &str, state: &str, outcome: &str, touched: u64) -> Listed {
        Listed {
            id: id.to_string(),
            title: format!("T {id}"),
            state: state.to_string(),
            outcome: outcome.to_string(),
            touched,
            ended: state == "ended",
            origin: "phone".to_string(),
            ..Listed::default()
        }
    }

    #[test]
    fn an_age_is_said_in_its_largest_whole_unit() {
        assert_eq!(age(1_000, 8_000), "7s");
        assert_eq!(age(0, 8_000), "");
        assert_eq!(age(1_000, 1_000 + 3 * 3_600_000), "3h");
        assert_eq!(age(1_000, 1_000 + 31 * 86_400_000), "31d");
        assert_eq!(age(5_000, 1_000), "0s");
    }

    #[test]
    fn sessions_fall_into_needs_input_working_and_completed_newest_first() {
        let all = [
            listed("old", "ended", "", 1),
            listed("done", "idle", "completed", 5),
            listed("busy", "working", "", 4),
            listed("ask", "waiting", "", 2),
            listed("idle", "idle", "", 3),
            listed("broke", "ended", "failed", 6),
        ];
        let rows = rows(&all, "idle", 10);
        let order: Vec<(&str, Group)> = rows
            .iter()
            .map(|row| (row.id.as_str(), row.group))
            .collect();
        assert_eq!(
            order,
            [
                ("idle", Group::NeedsInput),
                ("ask", Group::NeedsInput),
                ("busy", Group::Working),
                ("broke", Group::Completed),
                ("done", Group::Completed),
                ("old", Group::Completed),
            ]
        );
        let marks: Vec<Mark> = rows.iter().map(|row| row.mark).collect();
        assert_eq!(
            marks,
            [
                Mark::Waiting,
                Mark::Waiting,
                Mark::Working,
                Mark::Failed,
                Mark::Done,
                Mark::Stopped
            ]
        );
    }

    #[test]
    fn the_current_session_is_named_and_neither_it_nor_a_terminal_session_can_be_stopped() {
        let mut here = listed("here", "idle", "", 1);
        here.title.clear();
        let mut other = listed("other", "idle", "", 1);
        other.origin = "terminal".to_string();
        other.title.clear();
        let rows = rows(&[here, other, listed("bg", "working", "", 1)], "here", 2);
        let here = rows.iter().find(|row| row.id == "here").unwrap();
        assert_eq!(
            (here.title.as_str(), here.current, here.stoppable),
            ("current session", true, false)
        );
        let other = rows.iter().find(|row| row.id == "other").unwrap();
        assert_eq!(
            (other.title.as_str(), other.stoppable),
            ("new session", false)
        );
        assert!(rows.iter().find(|row| row.id == "bg").unwrap().stoppable);
        assert_eq!(
            rows.iter().find(|row| row.id == "bg").unwrap().said,
            "working"
        );
    }
}
