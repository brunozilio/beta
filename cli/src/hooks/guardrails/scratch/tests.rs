use super::Scratch;
use crate::hooks::guardrails::testing::attempt;

#[test]
fn the_computer_s_tmp_is_not_the_sandbox_s() {
    let allowed = |path: &str| {
        let attempt = attempt("read", "{}", &[path]);
        Scratch.check(&attempt.get(), &[]).is_ok()
    };
    assert!(allowed("src/main.rs"));
    assert!(!allowed("/tmp/other-session.txt"));
    assert!(!allowed("/private/tmp/x"));
    assert!(!allowed("../../tmp/x"));
}
