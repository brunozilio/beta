use super::*;

fn picks() -> Vec<Pick> {
    vec![Pick::Shell("job-1".to_string()), Pick::Agent(1)]
}

fn job(id: &str, running: bool, agent: bool) -> Job {
    Job {
        id: id.to_string(),
        command: id.to_string(),
        state: String::new(),
        running,
        agent,
    }
}

#[test]
fn the_arrows_move_the_selection_and_enter_opens_a_shell_or_views_an_agent() {
    let mut board = Board::default();
    assert_eq!(board.key(&Key::Up, &picks(), 0), Act::Nothing);
    assert_eq!(board.key(&Key::Enter, &picks(), 0), Act::Nothing);
    assert_eq!(board.open, Some("job-1".to_string()));
    board.key(&Key::Escape, &picks(), 0);
    board.key(&Key::Down, &picks(), 0);
    board.key(&Key::Down, &picks(), 0);
    assert_eq!(board.selected, 1);
    assert_eq!(board.key(&Key::Enter, &picks(), 0), Act::View(1));
    assert_eq!(board.open, None);
}

#[test]
fn inside_a_shell_the_arrows_scroll_and_escape_goes_back_while_left_never_leaves_the_list() {
    let mut board = Board::default();
    board.open_at(0, &picks());
    board.key(&Key::PageUp, &picks(), 4);
    assert_eq!(board.scroll, 4);
    board.key(&Key::Down, &picks(), 4);
    assert_eq!(board.scroll, 3);
    assert_eq!(board.key(&Key::Escape, &picks(), 4), Act::Nothing);
    assert_eq!(board.open, None);
    assert_eq!(board.key(&Key::Left, &picks(), 4), Act::Nothing);
    assert_eq!(board.key(&Key::Escape, &picks(), 4), Act::Close);
}

#[test]
fn x_stops_the_open_shell_or_else_the_selected_item() {
    let mut board = Board::default();
    let stop = Key::Text("x".to_string());
    board.selected = 1;
    assert_eq!(board.key(&stop, &picks(), 0), Act::Stop(Pick::Agent(1)));
    board.open_at(0, &picks());
    board.selected = 1;
    assert_eq!(
        board.key(&stop, &picks(), 0),
        Act::Stop(Pick::Shell("job-1".to_string()))
    );
    assert_eq!(Board::default().key(&stop, &[], 0), Act::Nothing);
}

#[test]
fn running_shells_come_first_then_background_agents_then_what_ended_newest_agent_first() {
    let mut live = Live::default();
    live.start("one", "explore", "one", "");
    live.start("two", "explore", "two", "");
    live.start("three", "explore", "three", "");
    live.settle();
    live.start("four", "explore", "four", "");
    let jobs = [
        job("agent-run", true, true),
        job("old", false, false),
        job("server", true, false),
    ];
    assert_eq!(
        items(&jobs, &live),
        [
            Pick::Shell("server".to_string()),
            Pick::Shell("agent-run".to_string()),
            Pick::Shell("old".to_string()),
            Pick::Agent(3),
            Pick::Agent(2),
            Pick::Agent(1)
        ]
    );
}
