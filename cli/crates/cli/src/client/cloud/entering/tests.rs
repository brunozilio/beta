use super::{Asked, With, exchanged, known, registered};
use local::callback::Callback;
use sdk::ports::Browser;
use std::time::Duration;
use testkit::ScriptedHttp;

struct NoBrowser;

impl Browser for NoBrowser {
    fn open(&self, _: &str, _: Option<&str>) -> Result<(), String> {
        Err("none".to_string())
    }
}

#[test]
fn only_a_server_that_takes_terminals_is_signed_in_to() {
    let http = ScriptedHttp::default();
    http.says(200, "{\"brand\":\"x\",\"terminals\":true}", &[]);
    http.says(200, "<html>", &[]);
    assert_eq!(known(&http, "https://a.b"), Ok(()));
    assert!(
        known(&http, "https://a.b")
            .unwrap_err()
            .contains("https://a.b")
    );
}

#[test]
fn a_code_the_server_refuses_gives_no_access() {
    let http = ScriptedHttp::default();
    http.says(200, "{\"access_token\":\"t\",\"scope\":\"terminal\"}", &[]);
    http.says(401, "{\"error\":\"no\"}", &[]);
    let callback = Callback::new(Duration::from_secs(1));
    let with = With {
        http: &http,
        callback: &callback,
        browser: &NoBrowser,
    };
    let asked = Asked {
        client: "c1",
        redirect: "http://localhost:5/callback",
        verifier: "v",
    };
    assert_eq!(
        exchanged(&with, "https://a.b", (&asked, "c"))
            .unwrap()
            .token,
        "t"
    );
    assert!(exchanged(&with, "https://a.b", (&asked, "c")).is_err());
}

#[test]
fn a_server_too_old_for_this_sign_in_says_to_update_it() {
    let http = ScriptedHttp::default();
    http.says(200, "{\"client_id\":\"made.x\"}", &[]);
    http.says(405, "{\"error\":\"no\"}", &[]);
    let ask = || registered(&http, "https://a.b", "http://localhost:5/callback");
    assert_eq!(ask(), Ok("made.x".to_string()));
    assert!(ask().unwrap_err().contains("update"));
}
