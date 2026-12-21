use super::super::Screen;
use super::super::mirrors::{Board, Outlet};
use commands::voice::{Chosen, Place, Voice};
use remote::{Phone, Seat};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use ui::board::{Background, Job};
use ui::terminal::Terminal;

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

fn seated(seat: Option<Seat>) -> Screen<Vec<u8>> {
    let main = Terminal::new(Vec::new(), Vec::new(), false);
    let screen = Screen::new(Arc::new(Mutex::new(main)));
    let outlet: Outlet<Vec<u8>> = Box::new(|_| Vec::new());
    let board: Board = Box::new(|_| Box::new(Idle));
    screen.mirror(outlet, board);
    if seat.is_some() {
        screen.mirrors.heard(Phone::Joined {
            phone: DESK,
            seat,
            columns: 60,
            rows: 20,
        });
        let started = Instant::now();
        while screen.mirrors.find(DESK).is_none() {
            assert!(started.elapsed() < Duration::from_secs(5), "timed out");
            thread::sleep(Duration::from_millis(5));
        }
    }
    screen
}

fn far(speaks: bool) -> Option<Seat> {
    Some(Seat {
        holds: true,
        echoes: true,
        speaks,
        ..Seat::default()
    })
}

fn chosen(runs: Place) -> Chosen {
    Chosen {
        name: "pm_santa".to_string(),
        runs,
    }
}

const NOWHERE: &str = "/nonexistent-voice-home";

#[test]
fn a_terminal_connected_from_afar_that_speaks_takes_the_voice_until_it_stops() {
    let screen = seated(far(true));
    let voice = screen.voice(NOWHERE);
    voice.start(&chosen(Place::Here)).unwrap();
    assert!(voice.on());
    voice.stop();
    assert!(!voice.on());
}

#[test]
fn a_terminal_afar_without_the_voice_is_told_to_download_it_there() {
    let screen = seated(far(false));
    let voice = screen.voice(NOWHERE);
    let problem = voice.start(&chosen(Place::Here)).unwrap_err();
    assert!(problem.contains("voice download there"), "{problem}");
    assert!(!voice.on());
}

#[test]
fn the_server_place_needs_a_terminal_afar_and_here_needs_the_voice_on_this_machine() {
    let screen = seated(None);
    let voice = screen.voice(NOWHERE);
    let problem = voice.start(&chosen(Place::Server)).unwrap_err();
    assert!(problem.contains("not connected to a server"), "{problem}");
    let problem = voice.start(&chosen(Place::Here)).unwrap_err();
    assert!(problem.contains("not on this computer yet"), "{problem}");
    let afar = seated(far(true));
    let problem = afar
        .voice(NOWHERE)
        .start(&chosen(Place::Server))
        .unwrap_err();
    assert!(problem.contains("not on this computer yet"), "{problem}");
}
