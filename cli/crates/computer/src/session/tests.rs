use super::testing::{Says, call, desk, taken};
use super::{Decision, Desk};
use json::Value;
use std::sync::atomic::AtomicBool;

fn approved(apps: &str) -> (Desk, super::testing::Log) {
    let (mut desk, log) = desk();
    let input = format!(r#"{{"apps":{apps},"reason":"test"}}"#);
    call(&mut desk, "request_access", &input).unwrap();
    (desk, log)
}

#[test]
fn nothing_is_seen_or_touched_before_approval() {
    let (mut desk, log) = desk();
    let refused = call(&mut desk, "screenshot", "{}").unwrap_err();
    assert!(refused.contains("request_access"), "{refused}");
    let input = json::parse(r#"{"apps":["Editor"],"reason":"x"}"#).unwrap();
    let cancel = AtomicBool::new(false);
    let denied = desk.call("request_access", &input, &Says(Decision::Deny), &cancel);
    assert!(denied.is_err());
    assert!(call(&mut desk, "screenshot", "{}").is_err());
    assert!(taken(&log).is_empty());
}

#[test]
fn only_approved_windows_are_drawn_and_reached() {
    let (mut desk, log) = approved(r#"["editor","Calculator"]"#);
    let shot = call(&mut desk, "screenshot", "{}").unwrap();
    assert_eq!(shot.images[0].media_type, "image/png");
    assert_eq!(taken(&log), ["capture 3", "capture 2"]);
    call(&mut desk, "left_click", r#"{"coordinate":[10,10]}"#).unwrap();
    let sent = taken(&log);
    assert_eq!(sent[1], "Press(1) 2 10,10 false []");
    let away = call(&mut desk, "left_click", r#"{"coordinate":[300,200]}"#);
    assert!(away.unwrap_err().contains("no approved application"));
    assert!(call(&mut desk, "open_application", r#"{"app":"Bank"}"#).is_err());
}

#[test]
fn the_private_order_decides_who_gets_a_click_and_the_keys() {
    let (mut desk, log) = approved(r#"["Editor","Calculator"]"#);
    call(&mut desk, "left_click", r#"{"coordinate":[60,60]}"#).unwrap();
    assert!(taken(&log)[0].starts_with("Move 2 "));
    call(&mut desk, "open_application", r#"{"app":"Calculator"}"#).unwrap();
    call(&mut desk, "left_click", r#"{"coordinate":[60,60]}"#).unwrap();
    assert!(taken(&log)[0].starts_with("Move 3 "));
    call(&mut desk, "type", r#"{"text":"oi"}"#).unwrap();
    assert_eq!(taken(&log), ["text 3 oi"]);
}

#[test]
fn a_held_button_drags_within_its_window_and_flags_guard_the_rest() {
    let (mut desk, log) = approved(r#"["Editor"]"#);
    call(&mut desk, "mouse_move", r#"{"coordinate":[10,10]}"#).unwrap();
    call(&mut desk, "left_mouse_down", "{}").unwrap();
    call(&mut desk, "mouse_move", r#"{"coordinate":[300,200]}"#).unwrap();
    call(&mut desk, "left_mouse_up", "{}").unwrap();
    assert!(taken(&log).iter().all(|line| line.contains(" 2 ")));
    let system = call(&mut desk, "key", r#"{"text":"alt+Tab"}"#);
    assert!(system.unwrap_err().contains("systemKeyCombos"));
    assert!(call(&mut desk, "read_clipboard", "{}").is_err());
    assert!(taken(&log).is_empty());
    let wider = r#"{"apps":["Editor"],"reason":"x","clipboardRead":true}"#;
    call(&mut desk, "request_access", wider).unwrap();
    assert_eq!(
        call(&mut desk, "read_clipboard", "{}").unwrap().text,
        "held"
    );
}

#[test]
fn an_open_menu_is_on_top_of_its_window_and_the_keys_stay_there() {
    let (mut desk, log) = approved(r#"["Editor"]"#);
    call(&mut desk, "right_click", r#"{"coordinate":[10,10]}"#).unwrap();
    call(&mut desk, "type", r#"{"text":"a"}"#).unwrap();
    call(&mut desk, "left_click", r#"{"coordinate":[30,30]}"#).unwrap();
    let sent = taken(&log);
    assert!(sent.contains(&"text 2 a".to_string()), "{sent:?}");
    assert!(
        sent.iter().any(|line| line.starts_with("Press(1) 4 ")),
        "{sent:?}"
    );
}

#[test]
fn an_opened_application_gets_the_keys_and_its_new_window_is_on_top() {
    let (mut desk, log) = desk();
    let apps = r#"{"apps":["Editor","Bank"],"reason":"x"}"#;
    call(&mut desk, "request_access", apps).unwrap();
    call(&mut desk, "left_click", r#"{"coordinate":[10,10]}"#).unwrap();
    desk.grants.iter_mut().for_each(|grant| {
        grant.app.id = grant.app.id.to_uppercase();
    });
    desk.focus = Some(2);
    desk.opening = Some("BANK".to_string());
    taken(&log);
    let early = call(&mut desk, "type", r#"{"text":"a"}"#);
    assert!(early.unwrap_err().contains("no window yet"));
    log.lock().unwrap().push("shown".to_string());
    call(&mut desk, "type", r#"{"text":"b"}"#).unwrap();
    assert!(taken(&log).contains(&"text 5 b".to_string()));
    assert_eq!(desk.order[0], 5);
}

#[test]
fn opening_an_application_raises_its_window_and_not_its_menu() {
    let (mut desk, _log) = approved(r#"["Editor"]"#);
    call(&mut desk, "right_click", r#"{"coordinate":[10,10]}"#).unwrap();
    call(&mut desk, "open_application", r#"{"app":"Editor"}"#).unwrap();
    assert_eq!(desk.focus, Some(2));
}

#[test]
fn zoom_keeps_the_pixels_a_dense_screen_has() {
    let (mut desk, log) = approved(r#"["Editor"]"#);
    let width = |desk: &mut Desk| {
        let zoomed = call(desk, "zoom", r#"{"region":[0,0,40,20]}"#).unwrap();
        let png = encoding::base64::decode(&zoomed.images[0].data).unwrap();
        u32::from_be_bytes(png[16..20].try_into().unwrap())
    };
    let flat = width(&mut desk);
    log.lock().unwrap().push("retina".to_string());
    assert_eq!(width(&mut desk), flat * 2);
}

#[test]
fn the_button_is_let_go_even_when_the_pointer_can_no_longer_move() {
    let (mut desk, log) = approved(r#"["Editor"]"#);
    call(&mut desk, "left_mouse_down", r#"{"coordinate":[10,10]}"#).unwrap();
    log.lock().unwrap().push("stolen".to_string());
    call(&mut desk, "left_mouse_up", "{}").unwrap();
    assert!(taken(&log).iter().any(|line| line.starts_with("Release")));
    assert!(desk.pressed.is_none());
}

#[test]
fn the_button_is_let_go_after_its_window_closed_and_when_the_session_ends() {
    let (mut desk, log) = approved(r#"["Editor"]"#);
    let released = |log: &super::testing::Log, window: &str| {
        let start = format!("Release(1) {window} ");
        taken(log).iter().any(|line| line.starts_with(&start))
    };
    call(&mut desk, "left_mouse_down", r#"{"coordinate":[10,10]}"#).unwrap();
    desk.pressed.iter_mut().for_each(|window| window.id = 99);
    call(&mut desk, "left_mouse_up", r#"{"coordinate":[300,200]}"#).unwrap();
    assert!(released(&log, "99"));
    call(&mut desk, "left_mouse_down", r#"{"coordinate":[10,10]}"#).unwrap();
    taken(&log);
    drop(desk);
    assert!(released(&log, "2"));
}

#[test]
fn a_batch_runs_in_order_and_stops_at_the_first_failure() {
    let (mut desk, log) = approved(r#"["Editor"]"#);
    let input = r#"{"actions":[{"action":"type","text":"a"},{"action":"left_click","coordinate":[300,200]},{"action":"type","text":"b"}]}"#;
    let failed = call(&mut desk, "computer_batch", input).unwrap_err();
    assert!(failed.contains("action 2 (left_click)"), "{failed}");
    assert_eq!(taken(&log), ["text 2 a"]);
    let nested = r#"{"actions":[{"action":"request_access","apps":["Bank"]}]}"#;
    assert!(call(&mut desk, "computer_batch", nested).is_err());
    let cancel = AtomicBool::new(true);
    let allow = Says(Decision::Background);
    assert!(desk.call("wait", &Value::Null, &allow, &cancel).is_err());
    taken(&log);
    let again = json::parse(r#"{"text":"Return","repeat":3}"#).unwrap();
    let stopped = desk.call("key", &again, &allow, &cancel);
    assert_eq!(stopped.unwrap_err(), "cancelled");
    assert!(taken(&log).is_empty());
}
