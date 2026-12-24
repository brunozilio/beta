use super::*;

fn run(session: &str, error: &str, ended_ms: i64) -> Run {
    Run {
        session: session.to_string(),
        error: error.to_string(),
        started_ms: 1_000,
        ended_ms,
        ..Run::default()
    }
}

#[test]
fn a_run_works_until_it_ends_and_one_that_ended_badly_says_whether_it_began() {
    assert_eq!(state(&run("", "", 0)), "working");
    assert_eq!(state(&run("s1", "", 2_000)), "ended");
    assert_eq!(state(&run("s1", "no account", 2_000)), "failed");
    assert_eq!(state(&run("", "no folder", 2_000)), "did not start");
}
