use super::spawned;
use crate::testing::programs;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn a_program_the_machine_does_not_have_is_an_answer_not_a_crash() {
    let ran = programs().run(&["no-such-program-here"], Path::new("/"));
    assert!(!ran.ok && ran.err.contains("is not installed"));
}

#[test]
fn a_program_reads_what_it_is_given_and_both_its_outputs_come_back() {
    let line = ["sh", "-c", "cat; echo $X >&2; exit 3"];
    let given = (Some("words"), &[("X", "said")][..]);
    let ran = programs().run_with(&line, Path::new("/"), given);
    assert_eq!(
        (ran.ok, ran.out.as_str(), ran.err.as_str()),
        (false, "words", "said\n")
    );
}

#[test]
fn a_program_that_stays_never_holds_the_output_of_one_started_with_it() {
    let over = AtomicBool::new(false);
    let slowest = thread::scope(|scope| {
        let staying = scope.spawn(|| {
            let mut all = Vec::new();
            while !over.load(Ordering::SeqCst) && all.len() < 60 {
                let mut command = programs().command("sleep");
                command.arg("8").stdout(Stdio::piped());
                all.push(spawned(&mut command).unwrap());
            }
            for mut each in all {
                let _ = each.kill();
                let _ = each.wait();
            }
        });
        let mut slowest = Duration::ZERO;
        for _ in 0..60 {
            let start = Instant::now();
            assert!(programs().run(&["true"], Path::new("/")).ok);
            slowest = slowest.max(start.elapsed());
        }
        over.store(true, Ordering::SeqCst);
        staying.join().unwrap();
        slowest
    });
    assert!(slowest < Duration::from_secs(6), "{slowest:?}");
}
