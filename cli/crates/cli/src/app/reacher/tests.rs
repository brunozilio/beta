use super::{Here, NOBODY, Reacher, Reaching};
use crate::screen::Screen;
use browser::relayed::Elsewhere;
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

struct Absent;

impl Elsewhere for Absent {
    fn call(&self, _: &str, _: &Value, _: &dyn Fn() -> bool) -> Option<Result<Value, String>> {
        None
    }
}

#[test]
fn a_visitor_whose_browser_is_gone_never_falls_to_the_owners() {
    let fitted = |visitor: bool| {
        let reaching = Reaching {
            browser: Some(Arc::new(Absent)),
            ..Reaching::default()
        };
        let guarded = reaching.guarded(Arc::new(move || visitor));
        guarded
            .browser
            .and_then(|to| to.call("navigate", &Value::Null, &|| false))
    };
    assert!(fitted(false).is_none());
    assert!(fitted(true).is_some_and(|answer| answer.is_err()));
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
    let refused = Hands::call(&reacher, "screenshot", &Value::Null, &Picks(None));
    assert_eq!(refused, Err(NOBODY.to_string()));
}
