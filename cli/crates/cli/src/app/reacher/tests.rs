use super::{Here, NOBODY, Reacher};
use crate::screen::Screen;
use computer::{App, Consent, Decision, Hands, Wanted};
use json::Value;
use sdk::front::Request;
use sdk::{Answer, Front, Question, Show};
use std::sync::{Arc, Mutex};
use ui::terminal::Terminal;

struct Picks(Option<usize>);

impl Front for Picks {
    fn show(&self, _: &Show) {}

    fn approve(&self, _: &Request) -> Answer {
        Answer::No
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        let at = self.0?;
        Some(vec![vec![questions[0].choices[at].0.clone()]])
    }

    fn cancelled(&self) -> bool {
        false
    }
}

#[test]
fn consent_at_this_terminal_is_only_what_was_picked() {
    let wanted = Wanted {
        apps: vec![App {
            id: "edit".to_string(),
            name: "Editor".to_string(),
        }],
        reason: String::new(),
        clipboard_read: false,
        clipboard_write: false,
        system_keys: false,
    };
    assert_eq!(Here(&Picks(Some(1))).ask(&wanted), Decision::Foreground);
    assert_eq!(Here(&Picks(None)).ask(&wanted), Decision::Deny);
}

#[test]
fn a_session_nobody_sits_at_reaches_no_computer() {
    let main = Terminal::new(Vec::new(), Vec::new(), false);
    let screen = Screen::new(Arc::new(Mutex::new(main)));
    let reacher = Reacher::new(screen.far());
    let refused = reacher.call("screenshot", &Value::Null, &Picks(None));
    assert_eq!(refused, Err(NOBODY.to_string()));
}
