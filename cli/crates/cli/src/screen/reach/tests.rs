use super::super::Screen;
use super::super::mirrors::{Board, Outlet};
use commands::voice::Place;
use remote::{Answer, Phone, Seat};
use sdk::ports::{Chunks, Head, Headers, Http, Reply};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use ui::board::{Background, Job};
use ui::terminal::Terminal;

const DESK: u64 = 4;
const LOCAL: &str = "http://127.0.0.1:47811/v1/chat/completions";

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

struct Near;

impl Http for Near {
    fn post(&self, _: &str, _: &Headers, _: &str) -> Result<Reply, String> {
        Ok(Reply {
            status: 200,
            body: "near".to_string(),
        })
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        self.post(url, headers, "")
    }

    fn stream(&self, _: &str, _: &Headers, _: &str, chunks: Chunks) -> Result<Head, String> {
        let head = Head {
            status: 200,
            headers: Vec::new(),
        };
        chunks(&head, b"near");
        Ok(head)
    }
}

fn seated(thinks: bool) -> Screen<Vec<u8>> {
    let main = Terminal::new(Vec::new(), Vec::new(), false);
    let screen = Screen::new(Arc::new(Mutex::new(main)));
    let outlet: Outlet<Vec<u8>> = Box::new(|_| Vec::new());
    let board: Board = Box::new(|_| Box::new(Idle));
    screen.mirror(outlet, board);
    let seat = Seat {
        holds: true,
        echoes: true,
        thinks,
        ..Seat::default()
    };
    screen.mirrors.heard(Phone::Joined {
        phone: DESK,
        seat: Some(seat),
        columns: 60,
        rows: 20,
    });
    let started = Instant::now();
    while screen.mirrors.find(DESK).is_none() {
        assert!(started.elapsed() < Duration::from_secs(5), "timed out");
        thread::sleep(Duration::from_millis(5));
    }
    screen
}

fn streamed(http: &dyn Http, url: &str) -> Result<String, String> {
    let mut got = Vec::new();
    http.stream(url, &[], "{}", &mut |_, data| {
        got.extend_from_slice(data);
        true
    })?;
    Ok(String::from_utf8(got).unwrap())
}

#[test]
fn the_local_model_is_asked_on_the_computer_connected_from_afar() {
    let screen = seated(true);
    let reach = screen.reach(&Near, Box::new(|| Place::Here));
    let answer = |data: &str, done| Answer {
        id: 1,
        status: 200,
        data: data.to_string(),
        done,
    };
    let got = thread::scope(|scope| {
        let asked = scope.spawn(|| streamed(&reach, LOCAL));
        thread::sleep(Duration::from_millis(50));
        let heard = |answer| {
            screen.mirrors.heard(Phone::Answered {
                phone: DESK,
                answer,
            })
        };
        heard(answer("data: a\n", false));
        heard(answer("data: b\n", true));
        asked.join().unwrap()
    });
    assert_eq!(got.unwrap(), "data: a\ndata: b\n");
    assert_eq!(
        streamed(&reach, "https://api.example.com/v1").unwrap(),
        "near"
    );
}

#[test]
fn the_server_place_or_a_computer_without_the_model_keeps_the_call_or_says_why() {
    let screen = seated(true);
    let server = screen.reach(&Near, Box::new(|| Place::Server));
    assert_eq!(streamed(&server, LOCAL).unwrap(), "near");
    let bare = seated(false);
    let reach = bare.reach(&Near, Box::new(|| Place::Here));
    let problem = streamed(&reach, LOCAL).unwrap_err();
    assert!(problem.contains("model download there"), "{problem}");
}
