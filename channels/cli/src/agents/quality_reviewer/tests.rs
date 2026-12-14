use super::*;

#[test]
fn is_read_only_and_ends_with_a_verdict() {
    assert!(QualityReviewer.read_only());
    assert_eq!(QualityReviewer.tools(), Some(TOOLS.to_vec()));
    assert!(
        QualityReviewer
            .instructions()
            .contains("a pattern the project already follows is not a finding")
    );
    assert!(QualityReviewer.instructions().contains("Verdict: approved"));
    assert!(QualityReviewer.instructions().contains("Efficiency"));
    assert!(QualityReviewer.instructions().contains("patches a symptom"));
}
