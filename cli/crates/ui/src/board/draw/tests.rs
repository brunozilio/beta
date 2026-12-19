use super::*;
use crate::live::End;
use crate::theme::Level;

fn plain() -> Theme {
    Theme::new(Level::Plain)
}

fn job(id: &str, command: &str, running: bool, agent: bool) -> Job {
    Job {
        id: id.to_string(),
        command: command.to_string(),
        state: if running { "running" } else { "stopped" }.to_string(),
        running,
        agent,
    }
}

fn view<'a>(theme: &'a Theme, jobs: &'a [Job], live: &'a Live, log: &'a str) -> View<'a> {
    View {
        theme,
        columns: 60,
        height: 20,
        jobs,
        live,
        log,
        notice: None,
    }
}

#[test]
fn the_list_groups_shells_background_agents_and_what_ended_earlier() {
    let theme = plain();
    let mut live = Live::default();
    live.start("explore-1", "explore", "Look", "find it");
    live.finish("explore-1", End::Done);
    let jobs = [
        job("bg_1", "npm start", true, false),
        job("bg_2", "background agent scout-1", true, true),
        job("bg_3", "make test", false, false),
    ];
    let shown = view(&theme, &jobs, &live, "");
    let picks = super::super::items(&jobs, &live);
    let (lines, rows) = Board::default().lines(&shown, &picks);
    let text: Vec<&str> = lines.iter().map(|line| line.trim_end()).collect();
    assert_eq!(text[1], "Background");
    assert_eq!(text[2], "2 background tasks");
    assert_eq!(text[4], "  Shells");
    assert!(text[5].starts_with("❯ ● npm start") && text[5].ends_with("running"));
    assert_eq!(text[7], "  Background agents");
    assert!(text[8].starts_with("  ● background agent scout-1"));
    assert_eq!(text[10], "  Earlier in this session (2)");
    assert!(text[11].starts_with("  ● make test") && text[11].ends_with("stopped"));
    assert!(text[12].starts_with("  ● Look") && text[12].ends_with("done"));
    assert_eq!(
        text[14],
        "↑/↓ to navigate · x to stop · enter to view · esc to close"
    );
    assert_eq!(rows[5], Some(0));
    assert_eq!(rows[12], Some(3));
    assert_eq!(rows.len(), lines.len());
}

#[test]
fn with_nothing_earlier_the_list_still_says_so() {
    let theme = plain();
    let live = Live::default();
    let jobs = [job("bg_1", "npm start", true, false)];
    let shown = view(&theme, &jobs, &live, "");
    let picks = super::super::items(&jobs, &live);
    let (lines, _) = Board::default().lines(&shown, &picks);
    assert!(
        lines
            .iter()
            .any(|line| line == "  Earlier in this session (0)")
    );
}

#[test]
fn an_open_shell_shows_the_end_of_its_log_and_scrolls_back() {
    let theme = plain();
    let live = Live::default();
    let jobs = [job("bg_1", "npm start", true, false)];
    let log: String = (1..=20).map(|n| format!("line {n}\n")).collect();
    let shown = View {
        height: 12,
        ..view(&theme, &jobs, &live, &log)
    };
    let picks = super::super::items(&jobs, &live);
    let mut board = Board::default();
    board.open_at(0, &picks);
    let (lines, _) = board.lines(&shown, &picks);
    assert_eq!(lines[1], "npm start");
    assert_eq!(lines[2], "bg_1 · running");
    assert_eq!(lines[lines.len() - 3], "line 20");
    assert_eq!(
        lines[lines.len() - 1],
        "↑/↓ to scroll · x to stop · esc to go back"
    );
    assert_eq!(board.most(&shown), 14);
    board.scroll = 14;
    let (lines, _) = board.lines(&shown, &picks);
    assert_eq!(lines[4], "line 1");
}
