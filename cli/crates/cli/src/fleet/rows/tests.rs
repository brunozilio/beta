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

#[test]
fn what_a_session_said_and_its_title_reach_the_list_without_escapes() {
    let mut told = listed("told", "idle", "", 1);
    told.said = "see \x1b]8;;https://evil.example\x07here\x1b]8;;\x07 \x1b[31mred".to_string();
    told.title = "t\x1b[2J".to_string();
    let rows = rows(&[told], "other", 2);
    assert!(!rows[0].said.contains('\x1b'), "{}", rows[0].said);
    assert!(!rows[0].title.contains('\x1b'), "{}", rows[0].title);
}
