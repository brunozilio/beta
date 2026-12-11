use super::*;
use crate::editor::Line;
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
    assert_eq!(fleet.key(&Key::Escape, &rows()), Act::Back);
    assert_eq!(fleet.key(&Key::Left, &rows()), Act::Back);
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
fn the_frame_groups_the_sessions_and_ends_with_the_chat_composer_and_its_keys() {
    let theme = Theme::new(Level::Plain);
    let view = View {
        theme: &theme,
        columns: 80,
        rows: 16,
        tick: 0,
    };
    let (frame, cursor) = Fleet::default().frame(&view, &rows());
    let lines: Vec<String> = frame.iter().map(|line| strip(line)).collect();
    assert_eq!(lines.len(), 16);
    let heads: Vec<usize> = ["Needs input", "Working", "Completed"]
        .iter()
        .map(|head| lines.iter().position(|line| line.contains(head)).unwrap())
        .collect();
    assert!(heads.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(heads[0], 1);
    assert!(lines[heads[0]].starts_with("  Needs input"));
    assert!(lines[heads[0] + 1].starts_with("❯ ✻ title here"));
    assert!(lines[heads[2] + 1].contains("· title old"));
    assert!(lines[heads[2] + 1].trim_end().ends_with("3m"));
    assert!(lines[11].starts_with("╭"));
    assert!(lines[12].starts_with("│ ❯  describe a task for a new session"));
    assert!(lines[13].starts_with("╰"));
    assert!(lines[14].starts_with("  enter to return"));
    assert!(lines[15].is_empty());
    assert_eq!(cursor, Some((12, 4)));
    assert!(lines.iter().all(|line| line.chars().count() <= 79));
}

#[test]
fn the_composer_is_the_one_the_chat_draws() {
    let theme = Theme::new(Level::Plain);
    let view = View {
        theme: &theme,
        columns: 60,
        rows: 12,
        tick: 0,
    };
    let fleet = Fleet {
        line: Line::of("fix it"),
        ..Fleet::default()
    };
    let (frame, cursor) = fleet.frame(&view, &rows());
    let (chat, at) = crate::terminal::composer(
        &theme,
        &fleet.line,
        &Default::default(),
        "",
        59,
        crate::theme::Tone::Dim,
    );
    assert_eq!(frame[frame.len() - 5..frame.len() - 2], chat[..]);
    assert_eq!(
        cursor.map(|(_, column)| column),
        at.map(|(_, column)| column)
    );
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
    let (frame, _) = fleet.frame(&view, &many);
    assert!(
        frame
            .iter()
            .any(|line| strip(line).starts_with("❯ · title 17"))
    );
}
