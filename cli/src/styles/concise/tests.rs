use super::Concise;
use crate::styles::Style;

#[test]
fn brevity_shortens_the_report_and_never_the_work() {
    assert!(
        Concise
            .instructions()
            .contains("Brevity is for your words, never for the work")
    );
    assert!(Concise.reminder().contains("never for the work"));
    assert!(
        !Concise
            .reminder()
            .contains("keep only what the person needs")
    );
}
