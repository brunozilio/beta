use super::*;

#[test]
fn is_read_only_and_ends_with_a_verdict() {
    assert!(SpecReviewer.read_only());
    assert_eq!(SpecReviewer.tools(), Some(TOOLS.to_vec()));
    assert!(
        SpecReviewer
            .instructions()
            .contains("acceptance criteria one by one")
    );
    assert!(SpecReviewer.instructions().contains("Verdict: approved"));
    assert!(
        SpecReviewer
            .instructions()
            .contains("safe when merged and deployed alone")
    );
}
