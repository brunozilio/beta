use super::{asked, delivered, refused};
use crate::audit;

#[test]
fn what_reaches_the_daemon_is_noted_but_a_look_and_never_a_key() {
    let home = std::env::temp_dir().join(format!("daemon-noted-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let said = |line: &str| json::parse(line).unwrap();
    asked(&home, &said(r#"{"type":"status","key":"K1"}"#));
    asked(&home, &said(r#"{"type":"web","on":true,"key":"K1"}"#));
    asked(
        &home,
        &said(r#"{"type":"dismiss","person":"ana","key":"K1"}"#),
    );
    refused(&home, &said(r#"{"type":"phone","key":"K1"}"#));
    let hello = said(r#"{"type":"event","watch":"ci","token":"K1","body":"B1"}"#);
    delivered(&home, &hello, &said(r#"{"type":"accepted"}"#));
    delivered(&home, &hello, &said(r#"{"type":"error"}"#));
    let text = std::fs::read_to_string(audit::path(&home)).unwrap();
    let did = |line: &str| {
        let line = said(line);
        let body = telemetry::logs::plain(telemetry::logs::records(&line)[0].get("body").unwrap());
        body.get("message").unwrap().as_str().unwrap().to_string()
    };
    let all: Vec<String> = text.lines().map(did).collect();
    assert_eq!(
        all,
        [
            "daemon web on",
            "daemon dismiss",
            "enter refused",
            "webhook",
            "webhook refused",
        ]
    );
    assert!(!text.contains("K1") && !text.contains("B1"));
    let _ = std::fs::remove_dir_all(&home);
}
