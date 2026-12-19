use super::*;
use crate::print::testing::{kind, talking};

struct Headless;

impl Browser for Headless {
    fn open(&self, _url: &str, _code: Option<&str>) -> Result<(), String> {
        Err("could not start xdg-open".to_string())
    }
}

#[test]
fn a_link_no_browser_opens_is_told_and_the_sign_in_goes_on() {
    let (printer, sink, _) = talking(&[]);
    let browser = ByHand {
        real: &Headless,
        console: &printer,
    };
    assert_eq!(browser.open("https://id.test/a", Some("U-1")), Ok(()));
    let events = sink.events();
    assert_eq!(kind(&events[0]), "notice");
    let said = events[0].to_json();
    assert!(said.contains("https://id.test/a"), "{said}");
    assert!(said.contains("U-1"), "{said}");
}
