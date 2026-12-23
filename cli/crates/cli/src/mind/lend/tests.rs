use super::{Lender, Route, lines, route};
use remote::{Answer, Asked};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn asked(path: &str) -> Asked {
    Asked {
        id: 7,
        method: "POST".to_string(),
        path: path.to_string(),
        body: "{}".to_string(),
    }
}

fn whole(lender: &Lender) -> Vec<Answer> {
    let (mut heard, started) = (Vec::new(), Instant::now());
    while !heard.last().is_some_and(|each: &Answer| each.done) {
        assert!(started.elapsed() < Duration::from_secs(5), "timed out");
        heard.extend(lender.answers());
        std::thread::sleep(Duration::from_millis(5));
    }
    heard
}

#[test]
fn leaving_stops_what_still_runs_and_keeps_its_answer_from_the_next_view() {
    let (ran, seen) = std::sync::mpsc::channel();
    let mut lender = Lender::default().computing(Arc::new(move |_, _, stop| {
        while !stop.load(std::sync::atomic::Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = ran.send(());
        (200, String::new())
    }));
    lender.ask(asked("/computer/wait"));
    lender.halt();
    assert!(seen.recv_timeout(Duration::from_secs(5)).is_ok());
    std::thread::sleep(Duration::from_millis(50));
    assert!(lender.answers().is_empty());
}

#[test]
fn only_the_model_and_known_shapes_of_tool_paths_are_served() {
    assert_eq!(route("GET", "/v1/models"), Route::Model);
    let shot = route("POST", "/computer/screenshot");
    assert_eq!(shot, Route::Computer("screenshot"));
    assert_eq!(route("POST", "/browser/find"), Route::Browser("find"));
    for path in ["/api/keys", "/v1/../x", "/computer/", "/computer/a/b"] {
        assert_eq!(route("POST", path), Route::Unknown, "{path}");
    }
    assert_eq!(route("GET", "/computer/screenshot"), Route::Unknown);
}

#[test]
fn a_long_answer_crosses_in_pieces_and_an_unoffered_one_is_refused() {
    let told = "é".repeat(200 * 1024);
    let given = told.clone();
    let lender = Lender::default().computing(Arc::new(move |_, _, _| (200, given.clone())));
    lender.ask(asked("/computer/screenshot"));
    let heard = whole(&lender);
    assert!(heard.len() > 2);
    assert!(heard.iter().all(|each| each.data.len() <= 128 * 1024));
    let joined: String = heard.iter().map(|each| each.data.as_str()).collect();
    assert_eq!(joined, told);
    lender.ask(asked("/browser/find"));
    assert_eq!(whole(&lender)[0].status, 404);
}

#[test]
fn only_whole_lines_cross_until_the_end_takes_the_rest() {
    let mut kept = "data: a\ndata: b".as_bytes().to_vec();
    assert_eq!(lines(&mut kept, false), "data: a\n");
    assert_eq!(lines(&mut kept, false), "");
    kept.extend_from_slice("ç\n".as_bytes());
    assert_eq!(lines(&mut kept, false), "data: bç\n");
    kept.extend_from_slice(b"tail");
    assert_eq!(lines(&mut kept, true), "tail");
    assert!(kept.is_empty());
}
