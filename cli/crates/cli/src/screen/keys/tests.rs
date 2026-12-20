use super::*;
use remote::audit::By;
use std::sync::Mutex;
use ui::terminal::Terminal;

fn screen() -> Screen<Vec<u8>> {
    Screen::new(Arc::new(Mutex::new(Terminal::new(
        Vec::new(),
        Vec::new(),
        false,
    ))))
}

fn usage(_: &dyn commands::Console, line: &str) -> Option<(Vec<commands::Tab>, usize)> {
    let tab = ("Usage".to_string(), vec!["12% used".to_string()]);
    (line == "/usage").then(|| (vec![tab], 0))
}

#[test]
fn a_status_panel_typed_during_a_turn_opens_at_once_while_other_lines_wait() {
    let screen = Screen::new(Arc::new(Mutex::new(Terminal::new(
        Vec::new(),
        Vec::new(),
        true,
    ))));
    assert_eq!(
        screen.typed(None, "/usage".to_string(), Some(&usage)),
        Ok(())
    );
    assert_eq!(
        screen.typed(None, "later".to_string(), Some(&usage)),
        Ok(())
    );
    assert_eq!(screen.queued(), Ok(Some((None, "later".to_string()))));
    assert_eq!(screen.queued(), Ok(None));
}

#[test]
fn a_status_panel_waits_in_the_queue_where_no_panel_can_open() {
    let screen = screen();
    assert_eq!(
        screen.typed(None, "/usage".to_string(), Some(&usage)),
        Ok(())
    );
    assert_eq!(screen.queued(), Ok(Some((None, "/usage".to_string()))));
}

#[test]
fn lines_typed_during_a_turn_come_back_in_order() {
    let screen = screen();
    lock(&screen.queue).extend([
        (None, "first".to_string(), By::owner("terminal")),
        (Some(7), "second".to_string(), By::owner("phone")),
    ]);
    assert_eq!(screen.queued(), Ok(Some((None, "first".to_string()))));
    assert_eq!(screen.queued(), Ok(Some((Some(7), "second".to_string()))));
    assert_eq!(screen.queued(), Ok(None));
}

#[test]
fn left_during_a_turn_stops_it_once_to_move_it_and_hands_over_the_typed_lines() {
    let screen = screen();
    assert!(!screen.take_moving());
    assert_eq!(screen.move_away(), Ok(()));
    assert_eq!(screen.move_away(), Ok(()));
    assert!(screen.cancel.load(Ordering::SeqCst));
    lock(&screen.queue).extend([(
        None,
        "also check the docs".to_string(),
        By::owner("terminal"),
    )]);
    assert!(screen.take_moving());
    assert!(!screen.take_moving());
    assert_eq!(
        screen.take_queue(),
        Ok(vec!["also check the docs".to_string()])
    );
    assert_eq!(screen.queued(), Ok(None));
}

#[test]
fn the_mode_key_moves_the_mode_the_screen_follows_and_nothing_before() {
    let screen = screen();
    screen.cycle(2);
    let mode = Arc::new(AtomicUsize::new(0));
    screen.follow(Arc::clone(&mode));
    screen.cycle(1);
    assert_eq!(mode.load(Ordering::SeqCst), 1);
}

#[test]
fn a_pump_that_panics_cancels_the_turn_and_says_so_instead_of_going_quiet() {
    let (sender, receiver) = std::sync::mpsc::channel();
    let term = Terminal::mirror(Vec::new(), 80, 24, receiver);
    let screen = Screen::new(Arc::new(Mutex::new(term)));
    let broken = |_: &dyn commands::Console, _: &str| -> Option<(Vec<commands::Tab>, usize)> {
        panic!("the pump broke")
    };
    for key in [ui::keys::Key::Text("hi".to_string()), ui::keys::Key::Enter] {
        sender.send(key).expect("send");
    }
    let mut cancelled = false;
    let mut work = || {
        let started = std::time::Instant::now();
        while !cancelled && started.elapsed() < std::time::Duration::from_secs(5) {
            cancelled = screen.cancel.load(Ordering::SeqCst);
            thread::sleep(POLL);
        }
    };
    let pumped = screen.pumped(&mut work, Some(&broken));
    assert!(cancelled);
    assert_eq!(
        pumped,
        Err("The keyboard reader stopped, so the turn was cancelled".to_string())
    );
}
