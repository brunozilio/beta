use crate::testing::programs;
use std::path::Path;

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
