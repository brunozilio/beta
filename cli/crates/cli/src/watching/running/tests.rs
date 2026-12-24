use super::*;
use std::path::Path;
use testkit::Memory;

const WATCH: &str =
    r#"{"name":"ci","folder":"/work","prompt":"Look.","every":5,"trigger":{"kind":"clock"}}"#;

fn said(lines: &str) -> Said {
    Said::read(lines.as_bytes())
}

#[test]
fn a_run_that_answers_keeps_its_session_and_no_error() {
    let heard = said(
        "{\"type\":\"text\",\"text\":\"hi\"}\nnot json\n{\"type\":\"result\",\"session\":\"s1\",\"text\":\"done\"}\n",
    );
    let ended = heard.ended("a warning");
    assert_eq!((ended.session.as_str(), ended.error.as_str()), ("s1", ""));
}

#[test]
fn a_run_that_never_answers_says_why_with_its_last_words() {
    let told = said("").ended("reading\nerror: no model chosen\n\n");
    assert_eq!(told.error, "no model chosen");
    assert_eq!(said("").ended("").error, SILENT);
    let refused = said("{\"type\":\"error\",\"text\":\"sign in again\"}");
    assert_eq!(refused.ended("other").error, "sign in again");
    assert_eq!(said("").ended(&"x".repeat(5_000)).error.len(), LONGEST);
}

#[test]
fn a_run_left_open_by_a_server_that_stopped_is_closed_when_it_starts_again() {
    let files = Memory::default();
    files.write("/h/watches/ci.json", WATCH).unwrap();
    let shelf = Shelf {
        files: &files,
        home: "/h",
    };
    let run = |id: &str, ended_ms: i64| Run {
        id: id.to_string(),
        ended_ms,
        ..Run::default()
    };
    shelf.keep_run("ci", &run("1-0", 0)).unwrap();
    shelf.keep_run("ci", &run("2-0", 7)).unwrap();
    settled(&files, "/h", 9);
    let left = shelf.run("ci", "1-0").unwrap();
    assert_eq!((left.ended_ms, left.error.as_str()), (9, LEFT));
    let whole = shelf.run("ci", "2-0").unwrap();
    assert_eq!((whole.ended_ms, whole.error.as_str()), (7, ""));
}

#[test]
fn a_run_says_who_asked_and_hands_the_message_whole_and_never_as_a_command() {
    let watch = Watch::read(&json::parse(&WATCH.replace("Look.", "!rm -rf /")).unwrap()).unwrap();
    let command = command("/h", (&watch, &Run::default())).unwrap();
    let args: Vec<&str> = command
        .get_args()
        .filter_map(|each| each.to_str())
        .collect();
    assert_eq!(args[0], "-p");
    assert!(args[1].starts_with("!rm -rf /\n"));
    assert!(args.contains(&"--by") && args.iter().any(|each| each.contains("watch ci")));
    assert!(!args.contains(&"--trust-workspace") && !args.contains(&"--input-format"));
    assert_eq!(command.get_current_dir(), Some(Path::new("/work")));
}
