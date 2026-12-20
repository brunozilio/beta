use super::{With, exchanged, known};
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
    http.says(200, "{\"token\":\"t\",\"name\":\"ana\"}", &[]);
    http.says(401, "{\"error\":\"no\"}", &[]);
    let callback = Callback::new(Duration::from_secs(1));
    let with = With {
        http: &http,
        callback: &callback,
        browser: &NoBrowser,
    };
    assert_eq!(
        exchanged(&with, "https://a.b", ("c", "v")).unwrap().token,
        "t"
    );
    assert!(exchanged(&with, "https://a.b", ("c", "v")).is_err());
}
