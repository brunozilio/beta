use super::super::Screen;
use super::super::mirrors::{Board, Outlet};
use super::{Can, Far, Unanswered, Whose};
use remote::audit::By;
use remote::{Answer, Phone, Seat};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use ui::board::{Background, Job};
use ui::terminal::Terminal;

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

fn joined(screen: &Screen<Vec<u8>>, phone: u64, computes: bool) {
    let seat = Seat {
        holds: true,
        computes,
        ..Seat::default()
    };
    screen.mirrors.heard(Phone::Joined {
        phone,
        seat: Some(seat),
        columns: 60,
        rows: 20,
    });
    let started = Instant::now();
    while screen.mirrors.find(phone).is_none() {
        assert!(started.elapsed() < Duration::from_secs(5), "timed out");
        thread::sleep(Duration::from_millis(5));
    }
}

fn knowing(screen: &Screen<Vec<u8>>) -> Far<Vec<u8>> {
    let mut far = screen.far();
    far.person = Box::new(|phone| {
        let name = if phone < 10 { "ana" } else { "bia" };
        let mut by = By::owner("terminal");
        by.who.id = name.to_string();
        Some(by)
    });
    far
}

#[test]
fn the_computer_is_the_one_of_who_commands_and_follows_that_person_back() {
    let screen = screen();
    let far = knowing(&screen);
    assert_eq!(far.whose(Can::Compute), Whose::Nobody);
    joined(&screen, 1, true);
    joined(&screen, 11, true);
    screen.command_from(Some(1));
    assert_eq!(far.whose(Can::Compute), Whose::Phone(1));
    assert_eq!(far.whose(Can::Browse), Whose::Nobody);
    screen.mirrors.heard(Phone::Left { phone: 1 });
    assert_eq!(far.whose(Can::Compute), Whose::Nobody);
    joined(&screen, 2, true);
    assert_eq!(far.whose(Can::Compute), Whose::Phone(2));
}

#[test]
fn who_commands_and_drops_before_a_first_call_reaches_nobody() {
    let screen = screen();
    let far = knowing(&screen);
    joined(&screen, 1, true);
    joined(&screen, 11, true);
    screen.command_from(Some(1));
    assert_eq!(far.whose(Can::Compute), Whose::Phone(1));
    screen.command_from(Some(11));
    screen.mirrors.heard(Phone::Left { phone: 11 });
    assert_eq!(far.whose(Can::Compute), Whose::Nobody);
}

#[test]
fn a_person_without_a_computer_never_borrows_another_ones() {
    let screen = screen();
    let far = knowing(&screen);
    joined(&screen, 1, false);
    joined(&screen, 11, true);
    screen.command_from(Some(1));
    assert_eq!(far.whose(Can::Compute), Whose::Nobody);
}

#[test]
fn an_answer_comes_back_whole_and_a_cancel_stops_the_wait() {
    let screen = screen();
    let far = knowing(&screen);
    joined(&screen, 1, true);
    let told = thread::scope(|scope| {
        let asked = scope.spawn(|| far.ask(1, ("/computer/wait", "{}"), &|| false));
        thread::sleep(Duration::from_millis(50));
        for (data, done) in [("a", false), ("b", true)] {
            screen.mirrors.heard(Phone::Answered {
                phone: 1,
                answer: Answer {
                    id: 1,
                    status: 200,
                    data: data.to_string(),
                    done,
                },
            });
        }
        asked.join().unwrap()
    });
    assert_eq!(told, Ok((200, "ab".to_string())));
    let stopped = far.ask(1, ("/computer/wait", "{}"), &|| true);
    assert_eq!(stopped, Err(Unanswered::Cancelled));
}
