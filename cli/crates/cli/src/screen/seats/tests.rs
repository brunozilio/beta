use super::super::Screen;
use super::super::mirrors::{Board, Outlet};
use super::lock;
use commands::Console;
use remote::{Phone, Seat};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use ui::board::{Background, Job};
use ui::terminal::Terminal;

const PHONE: u64 = 3;
const DESK: u64 = 4;

struct Idle;

impl Background for Idle {
    fn jobs(&self) -> Vec<Job> {
        Vec::new()
    }

    fn log(&self, _: &str) -> String {
        String::new()
    }

    fn stop_job(&self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn stop_agent(&self, _: &str) {}

    fn tell_agent(&self, _: &str, _: &str) {}

    fn fed(&self) -> Vec<ui::live::Fed> {
        Vec::new()
    }
}

fn screen() -> Screen<Vec<u8>> {
    let main = Terminal::new(Vec::new(), Vec::new(), false);
    let screen = Screen::new(Arc::new(Mutex::new(main)));
    let outlet: Outlet<Vec<u8>> = Box::new(|_| Vec::new());
    let board: Board = Box::new(|_| Box::new(Idle));
    screen.mirror(outlet, board);
    screen
}

fn join(screen: &Screen<Vec<u8>>, phone: u64, seat: Option<Seat>) {
    screen.mirrors.heard(Phone::Joined {
        phone,
        seat,
        columns: 60,
        rows: 20,
    });
    let started = Instant::now();
    while screen.mirrors.find(phone).is_none() {
        assert!(started.elapsed() < Duration::from_secs(5), "timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

fn seat(holds: bool) -> Option<Seat> {
    Some(Seat {
        holds,
        echoes: false,
        speaks: false,
        thinks: false,
        computes: false,
        browses: false,
        level: "ansi256".to_string(),
        shade: "dark".to_string(),
    })
}

#[test]
fn a_phone_is_not_here_and_a_terminal_that_only_looks_holds_nothing() {
    let screen = screen();
    join(&screen, PHONE, None);
    assert!(!screen.here(Some(PHONE)) && !screen.holds(Some(PHONE)));
    join(&screen, DESK, seat(false));
    assert!(screen.here(Some(DESK)) && !screen.holds(Some(DESK)));
    assert!(!screen.held());
    join(&screen, DESK + 1, seat(true));
    assert!(screen.holds(Some(DESK + 1)) && screen.held());
}

#[test]
fn a_secret_is_asked_at_the_terminal_even_when_a_phone_sent_the_command() {
    let screen = screen();
    join(&screen, PHONE, None);
    join(&screen, DESK, seat(true));
    screen.command_from(Some(PHONE));
    let desk = screen.mirrors.find(DESK).unwrap().ui;
    assert!(Arc::ptr_eq(&screen.private(), &desk));
    let typed = thread::scope(|scope| {
        let asking = scope.spawn(|| screen.secret("Token"));
        thread::sleep(Duration::from_millis(100));
        for (phone, keys) in [(PHONE, "stolen\r"), (DESK, "kept\r")] {
            let keys = keys.to_string();
            screen.mirrors.heard(Phone::Typed { phone, keys });
        }
        asking.join().unwrap()
    });
    assert_eq!(typed, Ok(Some("kept".to_string())));
}

#[test]
fn a_terminal_that_joins_late_gets_the_title_of_the_session() {
    let screen = screen();
    screen.name("fix the login");
    join(&screen, DESK, seat(true));
    let desk = screen.mirrors.find(DESK).unwrap().ui;
    assert_eq!(lock(&desk).theme().names(), ("ansi256", "dark"));
    assert_eq!(lock(&screen.mirrors.stage).settings.title, "fix the login");
}

#[test]
fn what_was_being_typed_is_still_there_when_the_terminal_links_again() {
    let screen = screen();
    join(&screen, DESK, seat(true));
    screen.set_line(Some(DESK), "half a tho");
    screen.mirrors.heard(Phone::Left { phone: DESK });
    join(&screen, PHONE, None);
    assert_eq!(lock(&screen.view(Some(PHONE))).line(), "");
    join(&screen, DESK + 1, seat(true));
    assert_eq!(lock(&screen.view(Some(DESK + 1))).line(), "half a tho");
    join(&screen, DESK + 2, seat(true));
    assert_eq!(lock(&screen.view(Some(DESK + 2))).line(), "");
}
