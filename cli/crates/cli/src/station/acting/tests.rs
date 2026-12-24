use super::{Step, act, step};
use std::time::Duration;

fn driven(text: &str) -> Result<String, String> {
    match step(&json::parse(text).unwrap())? {
        Step::Drive(line) => Ok(line.join(" ")),
        Step::Wait(time) => Ok(format!("wait {}", time.as_millis())),
    }
}

#[test]
fn each_action_becomes_the_moves_of_a_person() {
    let same = |given: &str, line: &str| assert_eq!(driven(given).as_deref(), Ok(line));
    same(
        r#"{"action":"click","x":10,"y":20}"#,
        "mousemove 10 20 click --repeat 1 --delay 60 1",
    );
    same(
        r#"{"action":"click","x":1,"y":2,"button":"right","count":2,"keys":"ctrl"}"#,
        "mousemove 1 2 keydown ctrl click --repeat 2 --delay 60 3 keyup ctrl",
    );
    same(
        r#"{"action":"drag","x":1,"y":2,"to_x":3,"to_y":4}"#,
        "mousemove 1 2 mousedown 1 sleep 0.1 mousemove 3 4 sleep 0.1 mouseup 1",
    );
    same(
        r#"{"action":"scroll","x":1,"y":2,"direction":"down"}"#,
        "mousemove 1 2 click --repeat 3 --delay 20 5",
    );
    same(
        r#"{"action":"type","text":"--help"}"#,
        "type --delay 12 -- --help",
    );
    same(
        r#"{"action":"key","keys":"ctrl+Enter"}"#,
        "key -- ctrl+Return",
    );
    same(r#"{"action":"wait","seconds":0.5}"#, "wait 500");
}

#[test]
fn what_is_outside_the_screen_or_no_key_is_refused() {
    let refused = |given: &str| driven(given).unwrap_err();
    assert!(refused(r#"{"action":"click","x":1280,"y":2}"#).contains("0 to 1279"));
    assert!(refused(r#"{"action":"click","y":2}"#).starts_with("x must"));
    assert!(refused(r#"{"action":"key","keys":"a; b"}"#).contains("not a key"));
    assert!(refused(r#"{"action":"click","x":1,"y":2,"count":9}"#).contains("1 to 3"));
    assert!(refused(r#"{"action":"wait","seconds":31}"#).contains("30"));
    assert!(refused(r#"{"action":"open"}"#).contains("not an action"));
}

#[test]
fn a_wrong_action_stops_the_call_before_anything_is_done() {
    let since = std::time::Instant::now();
    let both = r#"{"actions":[{"action":"wait","seconds":20},{"action":"key"}]}"#;
    let refused = act(&json::parse(both).unwrap());
    assert_eq!(refused, Err("action 2: keys is missing".to_string()));
    assert!(since.elapsed() < Duration::from_secs(5));
}
