use super::*;

fn run(session: &str, error: &str) -> Run {
    Run {
        session: session.to_string(),
        error: error.to_string(),
        started_ms: 1_000,
        ..Run::default()
    }
}

fn live(id: &str, state: &str) -> Running {
    Running {
        id: id.to_string(),
        state: state.to_string(),
        ..Running::default()
    }
}

#[test]
fn a_run_reads_its_state_from_the_daemon_and_one_gone_has_ended() {
    let running = [
        live("s1", "waiting"),
        live("s2", "working"),
        live("s3", "idle"),
    ];
    let at = |session: &str| state(&run(session, ""), &running, 2_000);
    assert_eq!(
        [at("s1"), at("s2"), at("s3"), at("s4")],
        [NEEDS_YOU, "working", "idle", "ended"]
    );
}

#[test]
fn a_run_without_a_session_is_starting_for_two_minutes_and_then_did_not_start() {
    assert_eq!(state(&run("", ""), &[], 2_000), "starting");
    assert_eq!(
        state(&run("", ""), &[], 1_000 + STARTING_MS),
        "did not start"
    );
    assert_eq!(
        state(&run("s1", "no folder"), &[live("s1", "idle")], 0),
        "did not start"
    );
}
