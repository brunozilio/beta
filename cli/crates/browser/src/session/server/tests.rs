use super::{chosen, told};
use crate::relayed::Elsewhere;
use crate::value::{is_true, list, object, string, text, text_result, texts};
use json::Value;
use std::sync::atomic::{AtomicBool, Ordering};

struct Far(Option<&'static str>);

impl Elsewhere for Far {
    fn apart(&self) -> Option<String> {
        self.0.map(str::to_string)
    }

    fn call(&self, _: &str, _: &Value, _: &dyn Fn() -> bool) -> Result<Value, String> {
        Err("unused".to_string())
    }
}

fn device(id: &str) -> Value {
    object(vec![("deviceId", string(id))])
}

fn using(server: &AtomicBool) -> Vec<String> {
    let mac = r#"[{"deviceId":"mac","inUse":true}]"#;
    let call = ("list_connected_browsers", &Value::Null);
    let answer = told(server, call, text_result(mac, false));
    let all = json::parse(&texts(&answer)).unwrap();
    let used = all.as_array().unwrap().iter();
    let used = used.filter(|each| is_true(each, "inUse"));
    used.map(|each| text(each, "deviceId").to_string())
        .collect()
}

#[test]
fn the_server_s_browser_is_listed_and_chosen_beside_the_person_s_and_left_for_it() {
    let server = AtomicBool::new(false);
    assert_eq!(using(&server), ["mac"]);
    assert!(chosen((&server, &Far(None)), "select_browser", &device("mac")).is_none());
    assert!(chosen((&server, &Far(None)), "navigate", &device("server")).is_none());
    assert!(chosen((&server, &Far(None)), "select_browser", &device("server")).is_some());
    assert_eq!(using(&server), ["server"]);
    let refused = text_result("no such browser", true);
    told(&server, ("select_browser", &device("gone")), refused);
    assert!(server.load(Ordering::SeqCst));
    let taken = text_result("Selected", false);
    told(&server, ("select_browser", &device("mac")), taken);
    assert_eq!(using(&server), ["mac"]);
}

#[test]
fn opening_localhost_in_the_person_s_browser_says_where_the_task_s_own_is() {
    let server = AtomicBool::new(false);
    let warned = |name: &str, input: &str| {
        let input = json::parse(input).unwrap();
        let answer = told(&server, (name, &input), text_result("done", false));
        assert_eq!(text(&list(&answer, "content")[0], "text"), "done");
        texts(&answer).contains("deviceId \"server\"")
    };
    for url in [
        "http://localhost:4817/",
        "localhost",
        "127.0.0.1:80",
        "http://[::1]/a",
    ] {
        assert!(
            warned("navigate", &format!(r#"{{"url":"{url}"}}"#)),
            "{url}"
        );
    }
    for url in [
        "https://localhost.example.com",
        "https://example.com/localhost",
    ] {
        assert!(
            !warned("navigate", &format!(r#"{{"url":"{url}"}}"#)),
            "{url}"
        );
    }
    let batch = r#"{"actions":[{"name":"navigate","input":{"url":"http://localhost:1/"}}]}"#;
    assert!(warned("browser_batch", batch));
    assert!(!warned("read_page", r#"{"url":"http://localhost"}"#));
}

#[test]
fn a_task_whose_commands_run_on_a_worker_hears_that_its_localhost_is_not_there() {
    let server = AtomicBool::new(false);
    let said = |far: Far| {
        let answer = chosen((&server, &far), "select_browser", &device("server"));
        texts(&answer.unwrap())
    };
    let apart = said(Far(Some("MacBook")));
    assert!(apart.contains("commands run on MacBook"));
    assert!(apart.contains("network_intercept, added before you navigate"));
    assert!(!said(Far(None)).contains("network_intercept"));
}
