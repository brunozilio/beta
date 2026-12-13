use super::*;

#[test]
fn is_read_only_and_ends_with_a_verdict() {
    assert!(SecurityReviewer.read_only());
    assert_eq!(SecurityReviewer.tools(), Some(TOOLS.to_vec()));
    assert!(
        SecurityReviewer
            .instructions()
            .contains("Report only what you are confident can be exploited")
    );
    assert!(
        SecurityReviewer
            .instructions()
            .contains("Verdict: approved")
    );
}
