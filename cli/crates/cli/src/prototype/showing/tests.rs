use super::*;

const GIVEN: &str = r#"{"action":"show","serve":"npx vite","port":5173,"path":"/orders?tab=open","width":1280,"height":800,"decisions":[{"name":"Lista","options":["Tabela","Por dia"]}]}"#;

fn read(text: &str) -> Result<Asked, String> {
    asked(&json::parse(text).unwrap())
}

#[test]
fn what_is_missing_to_serve_and_open_the_screen_is_said_before_anything_runs() {
    assert!(read(GIVEN).is_ok());
    for (from, to) in [
        ("npx vite", " "),
        ("5173", "0"),
        ("5173", "70000"),
        ("/orders", "orders"),
        ("1280", "12"),
    ] {
        assert!(read(&GIVEN.replacen(from, to, 1)).is_err(), "{from}: {to}");
    }
}

#[test]
fn each_mix_opens_the_screen_with_its_options_in_the_address() {
    let asked = read(GIVEN).unwrap();
    let shot = asked.shot("prototype_1", &[1]);
    assert_eq!(shot.path, "/orders?tab=open&prototype_1=Lista:1");
    assert_eq!((shot.port, shot.width, shot.height), (5173, 1280, 800));
}

#[test]
fn a_failure_brings_the_end_of_the_log() {
    let long = "x".repeat(TAIL + 5);
    let told = logged("it ended.", &format!("start{long}"));
    assert!(told.starts_with("it ended.\n") && !told.contains("start"));
    assert_eq!(logged("it ended.", " "), "it ended.");
}
