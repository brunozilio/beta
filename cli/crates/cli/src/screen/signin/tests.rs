use super::*;
use sdk::ports::{Arrival, Listening};
use std::sync::{Arc, Mutex};
use ui::terminal::Terminal;
use ui::theme::Level;

struct Opened(Mutex<Vec<String>>);

impl Browser for Opened {
    fn open(&self, url: &str, _code: Option<&str>) -> Result<(), String> {
        lock(&self.0).push(url.to_string());
        Ok(())
    }
}

struct Untouched;

impl Callback for Untouched {
    fn listen(&self, _port: u16, _path: &str) -> Result<Listening, String> {
        Err("unused".to_string())
    }
    fn next(&self, _at: usize, _state: &str, _others: &[&str]) -> Result<Arrival, String> {
        Err("unused".to_string())
    }
    fn code(&self, _answer: usize) -> Result<String, String> {
        Err("unused".to_string())
    }
    fn redirect(&self, _answer: usize, _to: &str) -> Result<(), String> {
        Err("unused".to_string())
    }
    fn finish(&self, _answer: usize, _error: Option<&str>) -> Result<(), String> {
        Err("unused".to_string())
    }
    fn cancel(&self, _cancelled: bool) {
        panic!("a sign-in without a screen has nothing to cancel");
    }
}

fn screen() -> Screen<Vec<u8>> {
    Screen::new(Arc::new(Mutex::new(Terminal::new(
        Vec::new(),
        Vec::new(),
        false,
    ))))
}

#[test]
fn a_waiting_panel_takes_the_link_and_nothing_is_printed() {
    let screen = screen();
    let real = Opened(Mutex::new(Vec::new()));
    let announced = Announced {
        real: &real,
        screen: &screen,
    };
    screen.waiting(true);
    announced.open("https://id.test/a", Some("U-1")).unwrap();
    let offer = screen.offered().unwrap();
    assert_eq!(offer.url, "https://id.test/a");
    assert_eq!(offer.code.as_deref(), Some("U-1"));
    assert_eq!(*lock(&real.0), vec!["https://id.test/a".to_string()]);
    screen.waiting(false);
    assert!(screen.offered().is_none());
}

#[test]
fn without_a_panel_the_link_is_a_notice() {
    let screen = screen();
    let real = Opened(Mutex::new(Vec::new()));
    let announced = Announced {
        real: &real,
        screen: &screen,
    };
    announced.open("https://id.test/a", None).unwrap();
    assert!(screen.offered().is_none());
    assert_eq!(lock(&real.0).len(), 1);
}

#[test]
fn without_a_screen_the_sign_in_runs_in_place_and_cannot_be_cancelled() {
    let screen = screen();
    let ui = Arc::new(Mutex::new(Terminal::new(Vec::new(), Vec::new(), false)));
    let on = Signing {
        ui: &ui,
        screen: &screen,
        callback: &Untouched,
        interactive: false,
    };
    assert_eq!(signing(&on, "Connect x", || Ok(7)).unwrap(), Some(7));
    assert_eq!(
        signing(&on, "Connect x", || Err::<u8, _>("refused".to_string())),
        Err("refused".to_string())
    );
}

#[test]
fn the_panel_shows_the_whole_link_on_every_row_and_the_code() {
    let theme = Theme::new(Level::TrueColor);
    let starting = described(&theme, None, 20);
    assert!(theme::strip(&starting.concat()).contains("Starting the sign-in"));
    let offer = Offer {
        url: "https://id.test/a-long-address".to_string(),
        code: Some("U-1".to_string()),
        opened: true,
    };
    let lines = described(&theme, Some(&offer), 12);
    let rows: Vec<&String> = lines
        .iter()
        .filter(|row| row.contains("\x1b]8;id="))
        .collect();
    assert_eq!(rows.len(), 3);
    let shown: String = rows.iter().map(|row| theme::strip(row)).collect();
    assert_eq!(shown, "https://id.test/a-long-address");
    assert!(theme::strip(&lines.concat()).contains("Enter this code there: U-1"));
}

struct Headless;

impl Browser for Headless {
    fn open(&self, _url: &str, _code: Option<&str>) -> Result<(), String> {
        Err("could not start xdg-open".to_string())
    }
}

#[test]
fn a_browser_that_does_not_open_keeps_the_sign_in_waiting_on_its_link() {
    let screen = screen();
    let announced = Announced {
        real: &Headless,
        screen: &screen,
    };
    announced.open("https://id.test/a", None).unwrap();
    screen.waiting(true);
    let url = "https://id.test/a?redirect_uri=http%3A%2F%2Flocalhost%3A5000%2Fcallback";
    announced.open(url, None).unwrap();
    let offer = screen.offered().unwrap();
    assert!(!offer.opened);
    assert!(offer.returns_here());
    let theme = Theme::new(Level::TrueColor);
    let shown = theme::strip(&described(&theme, Some(&offer), 200).join(" "));
    assert!(shown.contains("Could not open a browser here"), "{shown}");
    assert!(shown.contains(url), "{shown}");
    assert!(shown.contains("copy its address and paste it"), "{shown}");
}
