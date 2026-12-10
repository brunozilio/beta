use super::*;
use crate::theme::{Level, Theme, strip};

fn row(id: &str, group: Group, current: bool, live: bool) -> Row {
    Row {
        id: id.to_string(),
        title: format!("title {id}"),
        said: format!("said {id}"),
        age: "3m".to_string(),
        group,
        mark: Mark::Waiting,
        current,
        live,
        stoppable: live && !current,
    }
}

fn rows() -> Vec<Row> {
    vec![
        row("here", Group::NeedsInput, true, true),
        row("busy", Group::Working, false, true),
        row("old", Group::Completed, false, false),
    ]
}

fn typed(fleet: &mut Fleet, text: &str) {
    for c in text.chars() {
        fleet.key(&Key::Text(c.to_string()), &rows());
    }
}

#[test]
fn the_arrows_move_within_the_list_and_enter_opens_or_returns_to_the_current() {
    let mut fleet = Fleet::default();
    assert_eq!(fleet.key(&Key::Enter, &rows()), Act::Close);
    fleet.key(&Key::Up, &rows());
    fleet.key(&Key::Down, &rows());
    fleet.key(&Key::Down, &rows());
    fleet.key(&Key::Down, &rows());
    assert_eq!(fleet.key(&Key::Enter, &rows()), Act::Open("old".into()));
    fleet.key(&Key::Up, &rows());
    assert_eq!(fleet.key(&Key::Right, &rows()), Act::Open("busy".into()));
}

#[test]
fn the_selection_follows_its_session_when_the_list_changes() {
    let mut fleet = Fleet::default();
    fleet.key(&Key::Down, &rows());
    let mut moved = rows();
    moved.swap(0, 1);
    assert_eq!(fleet.at(&moved), 0);
    assert_eq!(fleet.key(&Key::Enter, &moved), Act::Open("busy".into()));
}

#[test]
fn typing_and_enter_start_a_new_session_and_esc_clears_then_returns() {
    let mut fleet = Fleet::default();
    typed(&mut fleet, "fix the login test");
    assert_eq!(fleet.key(&Key::Left, &rows()), Act::Nothing);
    fleet.key(&Key::Right, &rows());
    assert_eq!(
        fleet.key(&Key::Enter, &rows()),
        Act::Start("fix the login test".into())
    );
    typed(&mut fleet, "x");
    assert_eq!(fleet.key(&Key::Escape, &rows()), Act::Nothing);
    assert!(fleet.line.text.is_empty());
    assert_eq!(fleet.key(&Key::Escape, &rows()), Act::Close);
    assert_eq!(fleet.key(&Key::Left, &rows()), Act::Close);
}

#[test]
fn space_replies_to_the_chosen_session_and_esc_cancels_the_reply() {
    let mut fleet = Fleet::default();
    assert_eq!(fleet.key(&Key::Text(" ".into()), &rows()), Act::Close);
    fleet.key(&Key::Down, &rows());
    fleet.key(&Key::Text(" ".into()), &rows());
    assert_eq!(fleet.reply.as_deref(), Some("busy"));
    typed(&mut fleet, "yes, go on");
    assert_eq!(
        fleet.key(&Key::Enter, &rows()),
        Act::Reply {
            id: "busy".into(),
            text: "yes, go on".into()
        }
    );
    fleet.key(&Key::Text(" ".into()), &rows());
    assert_eq!(fleet.key(&Key::Escape, &rows()), Act::Nothing);
    assert_eq!(fleet.reply, None);
}

#[test]
fn ctrl_x_asks_to_remove_the_chosen_session() {
    let mut fleet = Fleet::default();
    fleet.key(&Key::End, &rows());
    fleet.selected = Some("old".into());
    assert_eq!(fleet.key(&Key::Remove, &rows()), Act::Remove("old".into()));
    assert_eq!(Fleet::default().key(&Key::Remove, &[]), Act::Nothing);
}

#[test]
fn the_frame_groups_the_sessions_and_keeps_the_composer_and_keys_at_the_bottom() {
    let theme = Theme::new(Level::Plain);
    let view = View {
        theme: &theme,
        columns: 80,
        rows: 16,
        tick: 0,
    };
    let frame = strip(&Fleet::default().frame(&view, &rows()));
    let lines: Vec<&str> = frame.split("\r\n").collect();
    assert_eq!(lines.len(), 16);
    let heads: Vec<usize> = ["Needs input", "Working", "Completed"]
        .iter()
        .map(|head| lines.iter().position(|line| line.contains(head)).unwrap())
        .collect();
    assert!(heads.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(lines[heads[0] + 1].starts_with("❯ ✻ title here"));
    assert!(lines[heads[2] + 1].contains("· title old"));
    assert!(lines[heads[2] + 1].trim_end().ends_with("3m"));
    assert!(lines[13].contains("describe a task for a new session"));
    assert!(lines[15].contains("enter to return"));
    assert!(lines.iter().all(|line| strip(line).chars().count() <= 80));
}

#[test]
fn a_long_list_scrolls_to_keep_the_chosen_session_in_view() {
    let theme = Theme::new(Level::Plain);
    let view = View {
        theme: &theme,
        columns: 60,
        rows: 10,
        tick: 0,
    };
    let many: Vec<Row> = (0..20)
        .map(|n| row(&n.to_string(), Group::Completed, false, false))
        .collect();
    let fleet = Fleet {
        selected: Some("17".into()),
        ..Fleet::default()
    };
    let frame = strip(&fleet.frame(&view, &many));
    assert!(frame.contains("❯ · title 17"));
}
