use super::Hands;
use computer::{App, Desk, Desktop, Display, Picture, Pointer, Target, Window};
use computer::{Chord, Modifier};
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};

struct Bare;

impl Desktop for Bare {
    fn displays(&mut self) -> Result<Vec<Display>, String> {
        Ok(Vec::new())
    }

    fn apps(&mut self) -> Result<Vec<App>, String> {
        Ok(vec![App {
            id: "edit".to_string(),
            name: "Editor".to_string(),
        }])
    }

    fn windows(&mut self) -> Result<Vec<Window>, String> {
        Ok(Vec::new())
    }

    fn capture(&mut self, _: &Window) -> Result<Picture, String> {
        Err("no".to_string())
    }

    fn pointer(
        &mut self,
        _: Target,
        _: (i32, i32),
        _: Pointer,
        _: &[Modifier],
    ) -> Result<(), String> {
        Ok(())
    }

    fn key(&mut self, _: Target, _: &Chord, _: bool) -> Result<(), String> {
        Ok(())
    }

    fn text(&mut self, _: Target, _: &str, _: &AtomicBool) -> Result<(), String> {
        Ok(())
    }

    fn launch(&mut self, _: &App) -> Result<(), String> {
        Ok(())
    }

    fn clipboard(&mut self) -> Result<String, String> {
        Ok(String::new())
    }

    fn set_clipboard(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn a_cancelled_browser_question_is_asked_again() {
    let hands = Hands::default();
    let hand = hands.browsing(&std::env::temp_dir().join("hands-browser-never-made"));
    let gone = AtomicBool::new(true);
    for _ in 0..2 {
        assert_eq!(hand("tabs_context_mcp", "{}", &gone).0, 403);
        let asked = hands.pending().expect("the person was not asked");
        assert!(asked.withdrawn(), "the dialog would stay open");
    }
}

#[test]
fn approval_waits_for_this_terminal_and_a_withdrawn_request_is_denied() {
    let hands = Hands::default();
    let hand = hands.computing_with(|| Ok(Desk::new(Box::new(Bare))));
    let wanted = r#"{"apps":["Editor"],"reason":"x"}"#;
    let stop = AtomicBool::new(false);
    let told = thread::scope(|scope| {
        let asked = scope.spawn(|| hand("request_access", wanted, &stop));
        let started = Instant::now();
        let pending = loop {
            if let Some(pending) = hands.pending() {
                break pending;
            }
            assert!(started.elapsed() < Duration::from_secs(5), "timed out");
            thread::sleep(Duration::from_millis(5));
        };
        assert!(pending.asked.body[0].contains("Editor"));
        pending.answer(Some(0));
        asked.join().unwrap()
    });
    assert!(told.1.contains("in the background"), "{}", told.1);
    let gone = AtomicBool::new(true);
    let refused = hand("request_access", wanted, &gone);
    assert!(refused.1.contains("error"), "{}", refused.1);
}
