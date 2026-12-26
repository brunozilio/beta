use super::{Asked, asked, checked, shown, told};
use remote::Overview;

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

#[test]
fn the_daemon_subcommand_shows_stops_restarts_and_reads_its_log() {
    for (text, wanted) in [
        ("daemon", Asked::Status),
        ("daemon status", Asked::Status),
        ("daemon busy", Asked::Busy),
        ("daemon update waiting", Asked::Update("waiting")),
        ("daemon update failed", Asked::Update("failed")),
        ("daemon check", Asked::Check),
        ("daemon stop", Asked::Stop),
        ("daemon restart", Asked::Restart),
        ("daemon logs", Asked::Logs),
        ("daemon run", Asked::Run),
    ] {
        assert_eq!(asked(&words(text)), Ok(Some(wanted)), "{text}");
    }
    assert_eq!(asked(&words("-p daemon")), Ok(None));
    assert!(asked(&words("daemon update sideways")).is_err());
    assert!(asked(&words("daemon fly")).unwrap_err().contains("status"));
}

#[test]
fn a_daemon_that_is_not_running_is_said_so() {
    let home = std::env::temp_dir().join(format!("cli-service-{}", std::process::id()));
    for each in [Asked::Status, Asked::Stop] {
        assert!(told(each, &home).unwrap().contains("not running"));
    }
}

#[test]
fn whether_it_is_busy_is_answered_with_a_number_alone() {
    let home = std::env::temp_dir().join(format!("cli-busy-{}", std::process::id()));
    assert_eq!(told(Asked::Busy, &home), Ok("0".to_string()));
    let waits = told(Asked::Update("waiting"), &home);
    assert_eq!(waits, Ok("0".to_string()));
}

#[test]
fn a_daemon_that_does_not_answer_is_never_said_to_be_idle() {
    let home = std::env::temp_dir().join(format!("cli-mute-{}", std::process::id()));
    let mute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let agent = mute.local_addr().unwrap().port();
    remote::files::write_ports(&home, remote::files::Ports { agent }).unwrap();
    assert_eq!(told(Asked::Busy, &home), Ok("unknown".to_string()));
    drop(mute);
    assert_eq!(told(Asked::Busy, &home), Ok("0".to_string()));
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn the_status_names_the_process_its_time_and_what_it_holds() {
    let overview = Overview {
        version: "1.2.3".into(),
        pid: 42,
        started: 1_000,
        working: 1,
        web: String::new(),
        pages: vec!["http://127.0.0.1:4747".into()],
    };
    let text = shown(&overview, 1_000 + 61 * 60_000);
    assert_eq!(
        text,
        "The daemon 1.2.3 runs as process 42\nRunning for: 1h 1min\nWork under way: 1\nWeb page: off\nPages of plugins: http://127.0.0.1:4747"
    );
}

#[test]
fn a_check_is_ok_only_when_this_version_runs_with_its_page() {
    let running = |version: &str, web: &str| {
        Ok(Overview {
            version: version.into(),
            pid: 42,
            started: 1,
            working: 0,
            web: web.into(),
            pages: Vec::new(),
        })
    };
    let own = env!("CARGO_PKG_VERSION");
    let page = "http://127.0.0.1:4749";
    assert_eq!(checked(running(own, page)), "ok");
    for wrong in [running("0.0.1", page), running(own, "")] {
        assert!(checked(wrong).starts_with("wrong: "));
    }
    let elsewhere = checked(Err("it is not running".to_string()));
    assert!(elsewhere.starts_with("unknown: "));
}
